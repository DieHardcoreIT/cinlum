import SwiftUI
import CryptoKit

private actor ProfileAvatarCache {
    static let shared = ProfileAvatarCache()
    private var memory: [String: Data] = [:]
    private var requests: [String: Task<Data?, Never>] = [:]

    private func path(_ identity: String) -> URL {
        let root = CinlumStorage.directory.appendingPathComponent("profile-avatars", isDirectory: true)
        try? FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let key = SHA256.hash(data: Data(identity.utf8)).map { String(format: "%02x", $0) }.joined()
        return root.appendingPathComponent(key)
    }

    func cached(_ identity: String) -> Data? {
        if let data = memory[identity] { return data }
        if let data = try? Data(contentsOf: path(identity)) {
            memory[identity] = data
            return data
        }
        return nil
    }

    func refreshed(_ identity: String, url: URL) async -> Data? {
        if let request = requests[identity] { return await request.value }
        let request = Task<Data?, Never> {
            let request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
            guard let (data, response) = try? await URLSession.shared.data(for: request),
                  let response = response as? HTTPURLResponse, (200..<300).contains(response.statusCode),
                  !data.isEmpty else { return nil }
            return data
        }
        requests[identity] = request
        let data = await request.value
        requests[identity] = nil
        return data
    }

    // Call only after decoding succeeds, so a failed refresh cannot replace a valid avatar.
    func save(_ data: Data, identity: String) {
        memory[identity] = data
        try? data.write(to: path(identity), options: .atomic)
    }
}

struct ProfileAvatar: View {
    let identity: String
    let url: String?
    var size: CGFloat = 44
    @EnvironmentObject private var appState: AppState
    @State private var image: PlatformImage?

    var body: some View {
        Group {
            if let image { Image(platformImage: image).resizable().aspectRatio(contentMode: .fill) }
            else { Circle().fill(.white.opacity(0.08)).overlay(Image(systemName: "person.fill").foregroundStyle(.secondary)) }
        }
        .frame(width: size, height: size).clipShape(Circle())
        .task(id: "\(identity)|\(url ?? "")|\(appState.profileAvatarRevision)") {
            if let data = await ProfileAvatarCache.shared.cached(identity), let cached = PlatformImage(data: data) { image = cached }
            guard let url, let url = URL(string: url),
                  let data = await ProfileAvatarCache.shared.refreshed(identity, url: url),
                  let refreshed = PlatformImage(data: data) else { return }
            await ProfileAvatarCache.shared.save(data, identity: identity)
            if !Task.isCancelled { image = refreshed }
        }
    }
}
