import SwiftUI

enum Look: String, CaseIterable {
    case auto = "Auto", light = "Light", dark = "Dark"
}

struct SettingsRoot: View {
    let chosen: Look
    @State private var pane: String? = "Appearance"
    @State private var search = ""

    var body: some View {
        NavigationSplitView {
            Sidebar(pane: $pane)
                .searchable(text: $search, placement: .sidebar)
                .toolbar(removing: .sidebarToggle)
                .navigationSplitViewColumnWidth(223)
        } detail: {
            AppearancePage(chosen: chosen)
                .navigationTitle("Appearance")
                .toolbar {
                    ToolbarItem(placement: .navigation) {
                        ControlGroup {
                            Button("Back", systemImage: "chevron.left") {}
                            Button("Forward", systemImage: "chevron.right") {}.disabled(true)
                        }
                        .controlGroupStyle(.navigation)
                    }
                }
        }
    }
}

struct Sidebar: View {
    @Binding var pane: String?

    var body: some View {
        List(selection: $pane) {
            ForEach(SettingsPane.groups.indices, id: \.self) { group in
                Section {
                    ForEach(SettingsPane.groups[group]) { pane in
                        Label { Text(pane.name) } icon: { Image(nsImage: pane.icon).resizable().frame(width: 20, height: 20) }
                            .tag(pane.name)
                    }
                }
            }
        }
        .listStyle(.sidebar)
    }
}

struct SettingsPane: Identifiable {
    let name: String
    let file: String
    var id: String { name }

    private static let folder = "/System/Library/ExtensionKit/Extensions/"

    @MainActor var icon: NSImage {
        file.hasPrefix("com.") ? Icons.type(file) : NSWorkspace.shared.icon(forFile: Self.folder + file + ".appex")
    }

    /// The order of the real sidebar, from its own list of sections. The row with the account is left out.
    static let groups: [[SettingsPane]] = [
        [.init(name: "Wi‑Fi", file: "Wi-Fi"), .init(name: "Bluetooth", file: "Bluetooth"),
         .init(name: "Network", file: "Network"), .init(name: "Battery", file: "com.apple.graphic-icon.battery")],
        [.init(name: "General", file: "GeneralSettings"), .init(name: "Accessibility", file: "AccessibilitySettingsExtension"),
         .init(name: "Appearance", file: "Appearance"), .init(name: "Desktop & Dock", file: "DesktopSettings"),
         .init(name: "Displays", file: "DisplaysExt"), .init(name: "Menu Bar", file: "ControlCenterSettings"),
         .init(name: "Siri", file: "SiriPreferenceExtension"), .init(name: "Spotlight", file: "SpotlightPreferenceExtension"),
         .init(name: "Wallpaper", file: "Wallpaper")],
        [.init(name: "Notifications", file: "NotificationsSettings"), .init(name: "Sound", file: "Sound"),
         .init(name: "Focus", file: "FocusSettingsExtension"), .init(name: "Screen Time", file: "ScreenTimePreferencesExtension")],
        [.init(name: "Lock Screen", file: "LockScreen"), .init(name: "Privacy & Security", file: "SecurityPrivacyExtension"),
         .init(name: "Touch ID & Password", file: "Touch ID & Password"), .init(name: "Users & Groups", file: "UsersGroups")],
    ]
}
