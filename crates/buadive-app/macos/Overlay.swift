// What the panels above all other windows have in common.
import AppKit
import SwiftUI

@MainActor
enum Overlay {
    /// A transparent panel on every Space that takes neither clicks nor the keyboard.
    static func makePanel(_ title: String, _ view: some View, size: CGSize) -> NSPanel {
        let panel = NSPanel(
            contentRect: CGRect(origin: .zero, size: size),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.title = title
        panel.isReleasedWhenClosed = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.hidesOnDeactivate = false
        panel.ignoresMouseEvents = true
        panel.level = NSWindow.Level(rawValue: 1000)
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        let host = NSHostingView(rootView: view)
        host.sizingOptions = []
        host.safeAreaRegions = []
        panel.contentView = host
        return panel
    }

    /// Between a place counted from the top of the main display and AppKit's, counted from the bottom.
    static func flip(_ point: CGPoint) -> CGPoint {
        CGPoint(x: point.x, y: (NSScreen.screens.first?.frame.height ?? 0) - point.y)
    }
}

/// Glass for a few words above any app. White words on a white page need it a little darker.
struct FloatingGlass<Outline: Shape>: ViewModifier {
    let shape: Outline
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content.glassEffect(scheme == .dark ? .regular.tint(.black.opacity(0.3)) : .regular, in: shape)
    }
}
