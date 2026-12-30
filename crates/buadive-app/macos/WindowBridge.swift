// The C functions that companion/native.rs calls. All of them run on the main thread.
import AppKit
import SwiftUI

typealias WindowCallback = @convention(c) (UnsafePointer<CChar>) -> Void

@MainActor
enum Windows {
    static let model = WindowModel()
    static let delegate = WindowDelegate()
    static let settingsDelegate = SettingsDelegate()
    static var main: NSWindow?
    static var settings: NSWindow?
    /// A window that fills the screen has to leave it before it can be hidden.
    static var hidesAfterFullScreen = false

    static func start(_ callback: @escaping WindowCallback) {
        model.send = { action in action.json.withCString(callback) }
        model.openSettings = openSettings
        PasswordCheck.turnOff()
        if main == nil { main = makeMain(model) }
        NotificationCenter.default.addObserver(
            forName: NSApplication.didUnhideNotification, object: nil, queue: .main
        ) { _ in MainActor.assumeIsolated { model.send(.refresh) } }
    }

    /// Glass needs a window that is not filled in.
    static func makeMain(_ model: WindowModel) -> NSWindow {
        let host = NSHostingController(rootView: MainWindow(model: model))
        host.sceneBridgingOptions = [.toolbars, .title]
        host.sizingOptions = [.minSize]
        let window = NSWindow(contentViewController: host)
        window.styleMask = [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView]
        window.isReleasedWhenClosed = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.toolbarStyle = .unified
        window.setContentSize(CGSize(width: 1040, height: 700))
        window.center()
        window.setFrameAutosaveName("BUADiveMain")
        window.collectionBehavior = [.fullScreenPrimary]
        window.delegate = delegate
        return window
    }

    static func makeSettings(_ model: WindowModel) -> NSWindow {
        let tabs = SettingsTabs()
        tabs.tabStyle = .toolbar
        tabs.transitionOptions = []
        for page in SettingsPage.allCases {
            let host = NSHostingController(rootView: SettingsPane(page: page, model: model))
            host.sizingOptions = [.preferredContentSize]
            host.title = page.title
            let item = NSTabViewItem(viewController: host)
            item.label = page.title
            item.image = NSImage(systemSymbolName: page.symbol, accessibilityDescription: nil)
            tabs.addTabViewItem(item)
        }
        let window = NSWindow(contentViewController: tabs)
        window.styleMask = [.titled, .closable, .fullSizeContentView]
        window.toolbarStyle = .preference
        window.isReleasedWhenClosed = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.delegate = settingsDelegate
        window.center()
        return window
    }

    static func openSettings(_ page: SettingsPage) {
        let window = settings ?? makeSettings(model)
        settings = window
        (window.contentViewController as? NSTabViewController)?.selectedTabViewItemIndex =
            SettingsPage.allCases.firstIndex(of: page) ?? 0
        bringForward(window)
    }

    static func open() {
        hidesAfterFullScreen = false
        if let main { bringForward(main) }
    }

    private static func bringForward(_ window: NSWindow) {
        NSApp.setActivationPolicy(.regular)
        useOwnMenu()
        // Rune puts its own menu bar in place at the end of the turn that starts the app.
        DispatchQueue.main.async(execute: useOwnMenu)
        if window.isMiniaturized { window.deminiaturize(nil) }
        window.makeKeyAndOrderFront(nil)
        NSApp.activate()
        model.send(.refresh)
    }

    private static func useOwnMenu() {
        guard NSApp.mainMenu !== MainMenu.shared else { return }
        NSApp.mainMenu = MainMenu.shared
        NSApp.windowsMenu = MainMenu.shared.item(withTitle: "Window")?.submenu
    }

    static func hide() {
        ShortcutRecorder.shared.stop()
        settings?.orderOut(nil)
        if let main, main.styleMask.contains(.fullScreen) {
            hidesAfterFullScreen = true
            main.toggleFullScreen(nil)
        } else {
            main?.orderOut(nil)
        }
    }

    /// Whether anyone can see a window. A covered one, or one on another desktop, does not count.
    static var areVisible: Bool { [main, settings].contains { $0?.occlusionState.contains(.visible) == true } }

    /// Somebody is looking at the newest task right now, with nothing in front of it.
    static var isInFront: Bool {
        guard let main, NSApp.isActive, main.isMainWindow, main.attachedSheet == nil else { return false }
        return main.occlusionState.contains(.visible) && model.state.run?.id == model.state.runs.first?.id
    }

    /// Nothing is sent to a window that cannot be seen, so it asks for the news when it comes back.
    static func catchUp(_ notification: Notification) {
        guard let window = notification.object as? NSWindow, window.occlusionState.contains(.visible) else { return }
        model.send(.refresh)
    }

    static func show(_ json: UnsafePointer<CChar>) -> Bool {
        guard let state = decode(json) else { return false }
        model.show(state)
        title(main, state)
        ShortcutRecorder.shared.listen(state.shortcut.recording)
        return true
    }

    static func title(_ window: NSWindow?, _ state: WindowState) {
        window?.title = state.run?.goal ?? "Titan"
    }

    static func decode(_ json: UnsafePointer<CChar>) -> WindowState? {
        do {
            return try JSONDecoder().decode(WindowState.self, from: Data(String(cString: json).utf8))
        } catch {
            NSLog("Titan window state: %@", String(describing: error))
            return nil
        }
    }
}

final class WindowDelegate: NSObject, NSWindowDelegate {
    /// The app decides whether closing hides the window or quits.
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        Windows.model.send(.close)
        return false
    }

    func windowDidChangeOcclusionState(_ notification: Notification) { Windows.catchUp(notification) }

    func windowDidExitFullScreen(_ notification: Notification) {
        guard Windows.hidesAfterFullScreen else { return }
        Windows.hidesAfterFullScreen = false
        Windows.main?.orderOut(nil)
    }
}

final class SettingsDelegate: NSObject, NSWindowDelegate {
    func windowDidChangeOcclusionState(_ notification: Notification) { Windows.catchUp(notification) }
    func windowDidResignKey(_ notification: Notification) { ShortcutRecorder.shared.stop() }
    func windowWillClose(_ notification: Notification) { ShortcutRecorder.shared.stop() }
}

/// Settings glide to the size of the page you pick, and the title follows.
final class SettingsTabs: NSTabViewController {
    override func tabView(_ tabView: NSTabView, didSelect item: NSTabViewItem?) {
        super.tabView(tabView, didSelect: item)
        ShortcutRecorder.shared.stop()
        view.window?.title = item?.label ?? ""
        fit(item?.viewController)
    }

    /// A page can grow while it is open, for example when a speech model has more to choose.
    override func preferredContentSizeDidChange(for page: NSViewController) {
        super.preferredContentSizeDidChange(for: page)
        guard tabViewItems.indices.contains(selectedTabViewItemIndex),
              tabViewItems[selectedTabViewItemIndex].viewController === page else { return }
        fit(page)
    }

    private func fit(_ page: NSViewController?) {
        guard let window = view.window, let page else { return }
        let size = window.frameRect(forContentRect: CGRect(origin: .zero, size: page.preferredContentSize)).size
        let old = window.frame
        guard size.height > 100, size != old.size else { return }
        window.setFrame(
            CGRect(x: old.minX, y: old.maxY - size.height, width: size.width, height: size.height),
            display: true, animate: window.isVisible && !Motion.calm)
    }
}

/// Takes the next key while a new shortcut is being chosen, so it does not type or press anything.
@MainActor
final class ShortcutRecorder {
    static let shared = ShortcutRecorder()
    private var monitor: Any?

    func listen(_ on: Bool) {
        if on, monitor == nil {
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
                MainActor.assumeIsolated { Self.take(event) }
                return nil
            }
        } else if !on, let current = monitor {
            NSEvent.removeMonitor(current)
            monitor = nil
        }
    }

    /// Ends the recording when the person turns to something else.
    func stop() {
        guard monitor != nil else { return }
        listen(false)
        Windows.model.send(.record(false))
    }

    private static func take(_ event: NSEvent) {
        let held = event.modifierFlags
        if event.keyCode == 53, held.isDisjoint(with: [.command, .control, .option, .shift]) {
            Windows.model.send(.record(false))
            return
        }
        guard let key = name(event) else { return }
        Windows.model.send(.shortcut(
            key: key, cmd: held.contains(.command), ctrl: held.contains(.control),
            alt: held.contains(.option), shift: held.contains(.shift)))
    }

    /// Shortcuts belong to a place on the keyboard, so letters and digits are named by the place they
    /// have on a US keyboard, whatever the current layout prints there.
    private static let places: [UInt16: String] = {
        let rows: [(String, [UInt16])] = [
            ("ABCDEFGHIJKLM", [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46]),
            ("NOPQRSTUVWXYZ", [45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6]),
            ("0123456789", [29, 18, 19, 20, 21, 23, 22, 26, 28, 25]),
        ]
        return Dictionary(uniqueKeysWithValues: rows.flatMap { names, codes in zip(codes, names.map(String.init)) })
    }()

    private static func name(_ event: NSEvent) -> String? {
        if event.keyCode == 49 { return "Space" }
        if let place = places[event.keyCode] { return place }
        guard let key = event.characters(byApplyingModifiers: [])?.unicodeScalars.first else { return nil }
        if (0xF704...0xF717).contains(key.value) { return "F\(key.value - 0xF703)" }
        return key.value > 32 && key.value < 0xF700 ? String(key) : nil
    }
}

@MainActor @_cdecl("bua_window_start")
func buaWindowStart(_ callback: @escaping WindowCallback) {
    Windows.start(callback)
}

@MainActor @_cdecl("bua_window_update")
func buaWindowUpdate(_ json: UnsafePointer<CChar>) -> Bool { Windows.show(json) }

@MainActor @_cdecl("bua_window_open")
func buaWindowOpen() { Windows.open() }

@MainActor @_cdecl("bua_window_hide")
func buaWindowHide() { Windows.hide() }

@MainActor @_cdecl("bua_window_visible")
func buaWindowVisible() -> Bool { Windows.areVisible }

@MainActor @_cdecl("bua_window_in_front")
func buaWindowInFront() -> Bool { Windows.isInFront }

/// Leaves only the notch and the menu bar icon, without a Dock icon, until a window opens.
@MainActor @_cdecl("bua_window_rest")
func buaWindowRest() { NSApp.setActivationPolicy(.accessory) }

@MainActor @_cdecl("bua_window_level")
func buaWindowLevel(_ level: Float) { Windows.model.hear(Double(level)) }

@MainActor @_cdecl("bua_window_picture")
func buaWindowPicture(
    _ json: UnsafePointer<CChar>, _ page: UnsafePointer<CChar>, _ dark: Bool, _ path: UnsafePointer<CChar>
) -> Bool {
    guard let state = Windows.decode(json) else { return false }
    return Picture.take(state, page: String(cString: page), dark: dark, path: String(cString: path))
}
