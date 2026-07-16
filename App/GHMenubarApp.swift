import SwiftUI

@main
struct GHMenubarApp: App {
    var body: some Scene {
        MenuBarExtra("GHMenubar", systemImage: "tray.full") {
            Text("Hello")
                .padding()
        }
        .menuBarExtraStyle(.window)
    }
}
