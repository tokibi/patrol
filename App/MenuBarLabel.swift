import SwiftUI
import Core

struct MenuBarLabel: View {
    let state: AppState

    var body: some View {
        HStack(spacing: 2) {
            Image(systemName: iconName)
            if state.badgeCount > 0 {
                Text("\(state.badgeCount)")
            }
        }
    }

    private var iconName: String {
        state.hasCIFailure ? "exclamationmark.triangle.fill" : "tray.full"
    }
}
