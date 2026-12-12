import SwiftUI

@main
struct CinlumiOSApp: App {
    @StateObject private var appState = AppState()

    #if CINLUM_PLAYBACK_CHECK
    @State private var check = CommandLine.arguments.contains("--cinlum-format-check")
    #endif

    var body: some Scene {
        WindowGroup {
            iOSRootView()
                #if CINLUM_PLAYBACK_CHECK
                .fullScreenCover(isPresented: $check) { PlaybackCheck() }
                #endif
                .environmentObject(appState)
                .onOpenURL { url in
                    appState.handleDeepLink(url)
                }
        }
    }
}
