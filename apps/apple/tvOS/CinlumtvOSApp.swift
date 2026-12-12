import SwiftUI

@main
struct CinlumtvOSApp: App {
    @StateObject private var appState = AppState()

    var body: some Scene {
        WindowGroup {
            tvOSRootView()
                .environmentObject(appState)
                .onOpenURL { url in
                    appState.handleDeepLink(url)
                }
        }
    }
}
