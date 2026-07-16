import SwiftUI
import Core

struct MenuBarLabel: View {
    let state: AppState

    var body: some View {
        HStack(spacing: 2) {
            Image(systemName: iconName)
            if state.reviewRequestedCount + state.unreadNotificationCount > 0 {
                Text("\(state.reviewRequestedCount + state.unreadNotificationCount)")
            }
        }
    }

    private var iconName: String {
        state.hasCIFailure ? "exclamationmark.triangle.fill" : "tray.full"
    }
}
