import AppKit
import SwiftUI

@main
@MainActor
struct Tool {
    /// Where the window stands, from the top left corner of the display.
    static let spot = CGPoint(x: 373, y: 132)

    static func main() {
        let words = CommandLine.arguments
        guard words.count > 2 else { return print("Usage: tool <folder with day.png and night.png> <light|dark|marks|icon> [style]") }
        Pictures.folder = words[1]
        NSApplication.shared.setActivationPolicy(.accessory)
        if words[2] == "icon" { return Pictures.saveSample(theme: words[3]) }
        if words[2] == "marks" { return Marks.save(to: words[1]) }
        if words[2] == "agent" { return saveAgent() }
        let dark = words[2] == "dark"
        NSApp.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        draw(dark ? "dark" : "light", dark)
        exit(0)
    }

    private static func draw(_ look: String, _ dark: Bool) {
        let wall = Pictures.wall(dark: dark).cgImage(forProposedRect: nil, context: nil, hints: nil)
        func save(_ image: CGImage?, _ name: String) { Renderer.save(image, "\(Pictures.folder)/\(name)-\(look).png") }

        save(page(Desktop(), dark, wall), "desk")
        save(page(Desktop(showsSettings: true, label: DockItem.settings), dark, wall), "label")
        save(page(Menus.finder, dark, nil), "menu-finder")
        save(page(Menus.settings, dark, nil), "menu-settings")
        let icon = Dock(showsSettings: true, label: nil, isBare: true)
            .frame(width: Panel.size.width, height: Panel.size.height, alignment: .bottom)
        save(page(icon, dark, nil), "settings")
        save(page(WindowShape(), dark, nil), "shape")
        for choice in dark ? [Look.dark] : [.light, .dark] {
            save(window(choice, dark, wall), "window-\(choice.rawValue.lowercased())")
        }
    }

    /// Glass takes on what is behind it, so the tags are drawn on a plain colour close to that of the desktop.
    private static func saveAgent() {
        NSApp.appearance = NSAppearance(named: .aqua)
        let plain = flat(NSColor(srgbRed: 0.86, green: 0.88, blue: 0.90, alpha: 1))
        for part in AgentPart.allCases {
            Renderer.save(page(AgentPointer(part: part), false, part == .arrow ? nil : plain), "\(Pictures.folder)/agent-\(part.rawValue).png")
        }
    }

    private static func flat(_ color: NSColor) -> CGImage? {
        let context = CGContext(data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        context?.setFillColor(color.cgColor)
        context?.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        return context?.makeImage()
    }

    private static func window(_ choice: Look, _ dark: Bool, _ wall: CGImage?) -> CGImage? {
        let window = SettingsWindow.make(dark: dark, chosen: choice)
        Renderer.hide(window)
        Renderer.settle(1.6)
        guard let layer = Renderer.contents(of: window) else { return nil }
        return Renderer.draw(layer, size: SettingsWindow.size, at: spot, on: wall, canvas: Panel.size)
    }

    private static func page(_ view: some View, _ dark: Bool, _ wall: CGImage?) -> CGImage? {
        let host = NSHostingView(rootView: view.environment(\.controlActiveState, .key).environment(\.appearsActive, true))
        let window = KeyWindow(
            contentRect: CGRect(origin: .zero, size: Panel.size), styleMask: .borderless, backing: .buffered, defer: false)
        window.isOpaque = false
        window.backgroundColor = .clear
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.contentView = host
        Renderer.hide(window)
        Renderer.settle(1.2)
        window.contentView = NSView()
        defer { window.close() }
        guard let layer = host.layer else { return nil }
        return Renderer.draw(layer, size: Panel.size, on: wall, canvas: Panel.size)
    }
}

/// Where the window is and where not, with the corners that the system gives to it.
private struct WindowShape: View {
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.clear
            RoundedRectangle(cornerRadius: SettingsWindow.corner, style: .continuous)
                .fill(.white)
                .frame(width: SettingsWindow.size.width, height: SettingsWindow.size.height)
                .offset(x: Tool.spot.x, y: Tool.spot.y)
        }
    }
}
