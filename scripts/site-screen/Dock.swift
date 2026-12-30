import AppKit
import SwiftUI

struct Dock: View {
    let showsSettings: Bool
    let label: String?
    /// Draws nothing but the icon of System Settings, at its place.
    var isBare = false

    static let tile: CGFloat = 56
    static let step: CGFloat = 59
    static let inside: CGFloat = 8
    static let height: CGFloat = 70
    static let gap: CGFloat = 5
    static let corner: CGFloat = 25
    static let rule: CGFloat = 17

    var body: some View {
        HStack(spacing: 0) {
            ForEach(DockItem.apps) { tile($0) }
            Capsule().fill(.primary.opacity(0.22)).frame(width: 1, height: Self.tile * 0.78).frame(width: Self.rule).opacity(isBare ? 0 : 1)
            ForEach(DockItem.things) { tile($0) }
        }
        .padding(.horizontal, Self.inside)
        .frame(height: Self.height)
        .background { if !isBare { DockGlass() } }
        .padding(.bottom, Self.gap)
    }

    private func tile(_ item: DockItem) -> some View {
        let isSettings = item.name == DockItem.settings
        let isShown = isBare ? isSettings : showsSettings || !isSettings
        return Image(nsImage: item.icon)
            .resizable()
            .interpolation(.high)
            .frame(width: Self.tile, height: Self.tile)
            .opacity(isShown ? 1 : 0)
            .frame(width: Self.step)
            .overlay(alignment: .bottom) {
                if item.isRunning, !isBare {
                    Circle().fill(.primary.opacity(0.75)).frame(width: 3.5, height: 3.5).offset(y: 5)
                }
            }
            .overlay(alignment: .top) {
                if item.name == label { DockLabel(text: item.name).fixedSize().offset(y: -44) }
            }
    }
}

/// The name that stands above an icon while the pointer is on it.
struct DockLabel: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.system(size: 13))
            .padding(.horizontal, 11)
            .frame(height: 26)
            .glassEffect(.regular, in: .capsule)
    }
}

/// The system's own glass, in the variant that the Dock uses.
struct DockGlass: NSViewRepresentable {
    private static let dockVariant = 2

    func makeNSView(context: Context) -> NSGlassEffectView {
        let view = NSGlassEffectView()
        view.cornerRadius = Dock.corner
        if view.responds(to: Selector(("set_variant:"))) { view.setValue(Self.dockVariant, forKey: "_variant") }
        return view
    }

    func updateNSView(_ view: NSGlassEffectView, context: Context) {}
}

@MainActor
struct DockItem: Identifiable {
    let name: String
    var path = ""
    var isRunning = false
    nonisolated var id: String { name }

    static let settings = "System Settings"

    var icon: NSImage {
        switch name {
        case "Calendar": Icons.calendar(year: 2027, month: 1, day: 12)
        case "Trash": NSImage(named: NSImage.trashEmptyName) ?? NSImage()
        case "Downloads": Icons.downloads
        default: NSWorkspace.shared.icon(forFile: path)
        }
    }

    private static func app(_ name: String, _ isRunning: Bool = false) -> DockItem {
        DockItem(name: name, path: "/System/Applications/\(name).app", isRunning: isRunning)
    }

    static let apps: [DockItem] = [
        DockItem(name: "Finder", path: "/System/Library/CoreServices/Finder.app", isRunning: true),
        app("Apps"),
        DockItem(name: "Safari", path: "/System/Cryptexes/App/System/Applications/Safari.app"),
        app("Messages"), app("Mail"), app("Maps"), app("Photos"), app("FaceTime"), app("Phone"),
        app("Calendar"), app("Contacts"), app("Reminders"), app("Notes"), app("TV"), app("Music"),
        app("App Store"), app(settings, true),
    ]

    static let things: [DockItem] = [
        DockItem(name: "Downloads"), DockItem(name: "Trash"),
    ]
}
