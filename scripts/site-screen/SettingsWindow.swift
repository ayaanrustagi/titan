import AppKit
import SwiftUI

/// Controls look switched off in a window that does not have the keyboard, so this one says that it has it.
final class KeyWindow: NSWindow {
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
    @objc(hasKeyAppearance) func hasKeyAppearance() -> Bool { true }
    @objc(hasMainAppearance) func hasMainAppearance() -> Bool { true }
    @objc(_hasActiveAppearance) func hasActiveAppearance() -> Bool { true }
    @objc(_hasActiveControls) func hasActiveControls() -> Bool { true }
    override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect { frame }
}

@MainActor
enum SettingsWindow {
    static let size = CGSize(width: 723, height: 640)
    /// What NSWindow itself answers on macOS 27.
    static let corner: CGFloat = 16

    static func make(dark: Bool, chosen: Look) -> KeyWindow {
        let page = SettingsRoot(chosen: chosen)
            .environment(\.controlActiveState, .key)
            .environment(\.appearsActive, true)
        let host = NSHostingController(rootView: page)
        host.sceneBridgingOptions = [.toolbars, .title]
        let window = KeyWindow(
            contentRect: CGRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.toolbarStyle = .unified
        window.contentViewController = host
        window.setContentSize(size)
        return window
    }
}
