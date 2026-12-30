import AppKit
import SwiftUI

/// The measures of a 13-inch MacBook Air at its default scaling, in points.
enum Panel {
    static let size = CGSize(width: 1470, height: 956)
    static let menuBar: CGFloat = 33
    static let notch = CGSize(width: 179, height: 32)
}

/// What belongs to the desktop picture: the glass of the Dock with its icons, and the right side of the menu bar.
struct Desktop: View {
    var showsSettings = false
    var label: String?

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.clear
            StatusItems()
                .frame(width: Panel.size.width, height: Panel.menuBar, alignment: .trailing)
            Dock(showsSettings: showsSettings, label: label)
                .frame(width: Panel.size.width, height: Panel.size.height, alignment: .bottom)
        }
        .frame(width: Panel.size.width, height: Panel.size.height)
    }
}

/// Words and symbols stand straight on the wallpaper: dark ones by day, light ones by night.
struct MenuInk: ViewModifier {
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content
            .font(.system(size: 13))
            .foregroundStyle(scheme == .dark ? Color.white : Color.black.opacity(0.88))
    }
}

struct Menus: View {
    let app: String
    let titles: [String]
    private static let gap: CGFloat = 11

    var body: some View {
        HStack(spacing: 0) {
            Image(systemName: "apple.logo")
                .font(.system(size: 15.5, weight: .regular))
                .offset(y: -0.5)
                .frame(width: 34)
            Text(app).fontWeight(.bold).padding(.horizontal, Self.gap)
            ForEach(titles, id: \.self) { Text($0).padding(.horizontal, Self.gap) }
        }
        .modifier(MenuInk())
        .padding(.leading, 9)
        .frame(width: Panel.size.width, height: Panel.menuBar, alignment: .leading)
        .frame(width: Panel.size.width, height: Panel.size.height, alignment: .topLeading)
    }

    static let finder = Menus(app: "Finder", titles: ["File", "Edit", "View", "Go", "Window", "Help"])
    static let settings = Menus(app: "System Settings", titles: ["File", "Edit", "View", "Window", "Help"])
}

struct StatusItems: View {
    var body: some View {
        HStack(spacing: 17) {
            Image(systemName: "battery.100percent").font(.system(size: 16.5, weight: .regular))
            Image(systemName: "wifi").font(.system(size: 14, weight: .semibold))
            Image(systemName: "magnifyingglass").font(.system(size: 13.5, weight: .semibold))
            Image(systemName: "switch.2").font(.system(size: 14, weight: .regular))
            HStack(spacing: 8) {
                Text("Tue Jan 12")
                Text("9:41 AM")
            }
            .monospacedDigit()
            .padding(.leading, -1)
        }
        .modifier(MenuInk())
        .padding(.trailing, 14)
    }
}
