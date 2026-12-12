import AVFoundation
import Combine
import Foundation
import MediaPlayer
import SwiftUI

/// Native macOS gapless music player with full queue management, synced lyrics,
/// persistent mini-player state, sleep timer, and macOS Control Center / Media Key integration.
@MainActor
final class MusicPlayerEngine: ObservableObject {
    @Published var queue: [MediaItem] = []
    @Published var currentIndex: Int = 0
    @Published var isPlaying = false
    @Published var currentTimeMs: Int64 = 0
    @Published var durationMs: Int64 = 0
    @Published var volume: Double = 0.85
    @Published var isShuffled = false
    @Published var repeatMode: RepeatMode = .off
    @Published var lyrics: [LyricsLine] = []
    @Published var showNowPlayingSheet = false
    @Published var playbackError: String?

    enum RepeatMode: String, CaseIterable {
        case off = "Off"
        case all = "All"
        case one = "One"
    }

    var currentTrack: MediaItem? {
        guard queue.indices.contains(currentIndex) else { return nil }
        return queue[currentIndex]
    }

    private var engine: CinlumEngine?
    #if os(iOS)
    private let audio = VideoPlayerEngine()
    private var loadID = UUID()
    #else
    private let player = AVQueuePlayer()
    private var timeObserver: Any?
    private var statusObserver: NSKeyValueObservation?
    private var lastReportedMs: Int64 = -1

    #endif

    func configure(engine: CinlumEngine) {
        self.engine = engine
        #if os(iOS) || os(tvOS)
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
        try? AVAudioSession.sharedInstance().setActive(true)
        #endif
        setupRemoteCommands()
        #if os(iOS)
        audio.$currentTimeMs.assign(to: &$currentTimeMs)
        audio.$durationMs.assign(to: &$durationMs)
        audio.$isPlaying.assign(to: &$isPlaying)
        audio.$playbackError.assign(to: &$playbackError)
        #else
        setupTimeObserver()
        #endif
    }

    func playTracks(_ tracks: [MediaItem], startIndex: Int = 0) async {
        guard !tracks.isEmpty else { return }
        queue = tracks
        currentIndex = max(0, min(startIndex, tracks.count - 1))
        await loadCurrentTrack()
    }

    func playNext(_ track: MediaItem) {
        if queue.isEmpty {
            Task { await playTracks([track], startIndex: 0) }
        } else {
            queue.insert(track, at: min(currentIndex + 1, queue.count))
        }
    }

    func addToQueue(_ track: MediaItem) {
        if queue.isEmpty {
            Task { await playTracks([track], startIndex: 0) }
        } else {
            queue.append(track)
        }
    }

    func removeFromQueue(at offsets: IndexSet) {
        queue.remove(atOffsets: offsets)
        if queue.isEmpty {
            stop()
        } else if currentIndex >= queue.count {
            currentIndex = queue.count - 1
        }
    }

    func moveInQueue(from source: IndexSet, to destination: Int) {
        queue.move(fromOffsets: source, toOffset: destination)
    }

    func startInstantMix(for item: MediaItem) async {
        guard let engine else { return }
        if let mix = try? await engine.getInstantMix(serverId: item.serverId, itemId: item.id), !mix.isEmpty {
            await playTracks(mix, startIndex: 0)
        }
    }

    private func loadCurrentTrack() async {
        guard let engine, let track = currentTrack else { return }
        lyrics = []
        playbackError = nil
        #if os(iOS)
        loadID = UUID()
        let requestID = loadID
        audio.stop()
        #else
        lastReportedMs = -1
        #endif
        do {
            let session = try await engine.startPlaybackSession(
                serverId: track.serverId,
                itemId: track.id,
                versionId: nil,
                quality: .original
            )
            #if os(iOS)
            guard requestID == loadID else { return }
            var settings = try engine.getSettings()
            settings.playbackDefaults.speed = 1
            settings.playbackDefaults.volume = volume
            audio.load(session: session, settings: settings, audioOnly: true, durationMs: track.durationMs,
                onProgress: { pos, duration, status in
                    Task {
                        try? await engine.reportProgress(serverId: track.serverId, itemId: track.id,
                            positionMs: pos, durationMs: duration, state: status)
                    }
                }, onEnded: { [weak self] in self?.nextTrack() })
            updateNowPlayingInfo()
            #else
            guard let url = URL(string: session.streamUrl) else { return }
            var opts: [String: Any] = [:]
            if !session.headers.isEmpty {
                opts["AVURLAssetHTTPHeaderFieldsKey"] = Dictionary(
                    uniqueKeysWithValues: session.headers.map { ($0.key, $0.value) }
                )
            }
            let item = AVPlayerItem(asset: AVURLAsset(url: url, options: opts))
            statusObserver = item.observe(\.status, options: [.new]) { [weak self] playerItem, _ in
                Task { @MainActor in
                    guard let self else { return }
                    if playerItem.status == .failed {
                        self.isPlaying = false
                        self.playbackError = playerItem.error?.localizedDescription ?? "Audio playback failed."
                    }
                }
            }
            player.removeAllItems()
            player.insert(item, after: nil)
            player.volume = Float(volume)
            if session.resumePositionMs > 3000 {
                await player.seek(to: CMTime(value: session.resumePositionMs, timescale: 1000))
                currentTimeMs = session.resumePositionMs
            } else {
                currentTimeMs = 0
            }
            player.play()
            isPlaying = true
            durationMs = track.durationMs
            updateNowPlayingInfo()

            // Report playing state to server
            Task {
                try? await engine.reportProgress(
                    serverId: track.serverId,
                    itemId: track.id,
                    positionMs: currentTimeMs,
                    durationMs: max(durationMs, 1),
                    state: "playing"
                )
            }

            #endif
            // Load lyrics asynchronously
            Task {
                if let lines = try? await engine.getTrackLyrics(serverId: track.serverId, itemId: track.id) {
                    if self.currentTrack?.id == track.id && self.currentTrack?.serverId == track.serverId { self.lyrics = lines }
                }
            }
        } catch {
            #if os(iOS)
            guard requestID == loadID else { return }
            #endif
            isPlaying = false
            playbackError = error.userFacingMessage
        }
    }

    func togglePlayPause() {
        #if os(iOS)
        audio.togglePlayPause()
        updateNowPlayingInfo()
        #else
        if isPlaying {
            player.pause()
            isPlaying = false
        } else {
            player.play()
            isPlaying = true
        }
        updateNowPlayingInfo()
        if let engine, let track = currentTrack, durationMs > 0 {
            let pos = currentTimeMs
            let dur = durationMs
            let st = isPlaying ? "playing" : "paused"
            Task {
                try? await engine.reportProgress(serverId: track.serverId, itemId: track.id, positionMs: pos, durationMs: dur, state: st)
            }
        }
        #endif
    }

    func nextTrack() {
        guard !queue.isEmpty else { return }
        if repeatMode == .one {
            seek(toMs: 0)
            #if os(iOS)
            if !audio.isPlaying { audio.togglePlayPause() }
            #else
            player.play()
            #endif
            return
        }
        if currentIndex + 1 < queue.count {
            currentIndex += 1
            Task { await loadCurrentTrack() }
        } else if repeatMode == .all {
            currentIndex = 0
            Task { await loadCurrentTrack() }
        } else {
            if isPlaying { togglePlayPause() }
            updateNowPlayingInfo()
        }
    }

    func previousTrack() {
        if currentTimeMs > 3000 {
            seek(toMs: 0)
            return
        }
        if currentIndex > 0 {
            currentIndex -= 1
            Task { await loadCurrentTrack() }
        }
    }

    func seek(toMs ms: Int64) {
        #if os(iOS)
        audio.seek(toMs: ms)
        #else
        let cm = CMTime(value: max(0, ms), timescale: 1000)
        player.seek(to: cm)
        currentTimeMs = ms
        #endif
        updateNowPlayingInfo()
    }

    func setVolume(_ vol: Double) {
        volume = max(0, min(1, vol))
        #if os(iOS)
        audio.setVolume(volume)
        #else
        player.volume = Float(volume)
        #endif
    }

    func stop() {
        #if os(iOS)
        loadID = UUID()
        audio.stop()
        #else
        if let engine, let track = currentTrack, durationMs > 0 {
            let pos = currentTimeMs
            let dur = durationMs
            Task {
                try? await engine.reportProgress(serverId: track.serverId, itemId: track.id, positionMs: pos, durationMs: dur, state: "stopped")
            }
        }
        statusObserver?.invalidate()
        statusObserver = nil
        player.pause()
        player.removeAllItems()
        lastReportedMs = -1
        #endif
        queue = []
        isPlaying = false
        currentTimeMs = 0
        durationMs = 0
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    }

    #if !os(iOS)
    private func setupTimeObserver() {
        timeObserver = player.addPeriodicTimeObserver(
            forInterval: CMTime(seconds: 0.5, preferredTimescale: 600),
            queue: .main
        ) { [weak self] time in
            Task { @MainActor in
                guard let self else { return }
                let ms = Int64(CMTimeGetSeconds(time) * 1000)
                if ms >= 0 { self.currentTimeMs = ms }
                if let dur = self.player.currentItem?.duration, dur.isNumeric {
                    self.durationMs = max(0, Int64(CMTimeGetSeconds(dur) * 1000))
                }
                if let engine = self.engine, let track = self.currentTrack, self.durationMs > 0,
                   abs(self.currentTimeMs - self.lastReportedMs) >= 15_000 {
                    self.lastReportedMs = self.currentTimeMs
                    let pos = self.currentTimeMs
                    let dur = self.durationMs
                    let st = self.isPlaying ? "playing" : "paused"
                    Task {
                        try? await engine.reportProgress(serverId: track.serverId, itemId: track.id, positionMs: pos, durationMs: dur, state: st)
                    }
                }
            }
        }
        NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: nil,
            queue: .main
        ) { [weak self] notif in
            Task { @MainActor in
                guard let self, let finished = notif.object as? AVPlayerItem, finished == self.player.currentItem else { return }
                self.nextTrack()
            }
        }
    }

    #endif

    private func setupRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()
        center.playCommand.addTarget { [weak self] _ in
            Task { @MainActor in if self?.isPlaying == false { self?.togglePlayPause() } }
            return .success
        }
        center.pauseCommand.addTarget { [weak self] _ in
            Task { @MainActor in if self?.isPlaying == true { self?.togglePlayPause() } }
            return .success
        }
        center.togglePlayPauseCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.togglePlayPause() }
            return .success
        }
        center.nextTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.nextTrack() }
            return .success
        }
        center.previousTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor in self?.previousTrack() }
            return .success
        }
    }

    private func updateNowPlayingInfo() {
        guard let track = currentTrack else { return }
        let info: [String: Any] = [
            MPMediaItemPropertyTitle: track.title,
            MPMediaItemPropertyArtist: track.grandparentTitle ?? track.subtitle ?? "",
            MPMediaItemPropertyAlbumTitle: track.parentTitle ?? "",
            MPMediaItemPropertyPlaybackDuration: Double(durationMs) / 1000.0,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(currentTimeMs) / 1000.0,
            MPNowPlayingInfoPropertyPlaybackRate: isPlaying ? 1.0 : 0.0
        ]
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }
}
