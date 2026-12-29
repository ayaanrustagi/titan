import AppKit

/// The menu bar. Commands that SwiftUI and AppKit already know go to whatever has the keyboard.
@MainActor
final class MainMenu: NSObject {
    static let shared = MainMenu().make()
    /// Menu items do not keep their target alive.
    private static var keeper: MainMenu?

    private func make() -> NSMenu {
        Self.keeper = self
        let bar = NSMenu()
        add(to: bar, "Titan", [
            system("About Titan", #selector(NSApplication.orderFrontStandardAboutPanel(_:))), nil,
            own("Settings…", #selector(settings), ","), nil,
            system("Hide Titan", #selector(NSApplication.hide(_:)), "h"),
            system("Hide Others", #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]),
            system("Show All", #selector(NSApplication.unhideAllApplications(_:))), nil,
            system("Quit Titan", #selector(NSApplication.terminate(_:)), "q"),
        ])
        add(to: bar, "File", [
            own("New Task", #selector(newTask), "n"), own("Stop Task", #selector(stop), "."), nil,
            own("Clear Memory…", #selector(clearMemory), ""), nil,
            system("Close", #selector(NSWindow.performClose(_:)), "w"),
        ])
        add(to: bar, "Edit", [
            system("Undo", Selector(("undo:")), "z"), system("Redo", Selector(("redo:")), "z", [.command, .shift]), nil,
            system("Cut", #selector(NSText.cut(_:)), "x"), system("Copy", #selector(NSText.copy(_:)), "c"),
            system("Paste", #selector(NSText.paste(_:)), "v"), system("Select All", #selector(NSText.selectAll(_:)), "a"),
        ])
        add(to: bar, "View", [
            own("Summary", #selector(summary), "1"), own("Details", #selector(details), "2"), nil,
            system("Show Sidebar", #selector(NSSplitViewController.toggleSidebar(_:)), "s", [.command, .control]),
            system("Enter Full Screen", #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control]),
        ])
        add(to: bar, "Window", [
            system("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m"),
            system("Zoom", #selector(NSWindow.performZoom(_:))), nil,
            own("Titan", #selector(main), "0"),
        ])
        return bar
    }

    @discardableResult
    private func add(to bar: NSMenu, _ title: String, _ items: [NSMenuItem?]) -> NSMenu {
        let menu = NSMenu(title: title)
        items.forEach { menu.addItem($0 ?? .separator()) }
        let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        holder.submenu = menu
        bar.addItem(holder)
        return menu
    }

    private func system(
        _ title: String, _ action: Selector, _ key: String = "", _ held: NSEvent.ModifierFlags = .command
    ) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = held
        return item
    }

    private func own(_ title: String, _ action: Selector, _ key: String) -> NSMenuItem {
        let item = system(title, action, key)
        item.target = self
        return item
    }

    @objc private func settings() { Windows.openSettings(.general) }
    @objc private func newTask() { show(.newTask) }
    @objc private func stop() { Windows.model.send(.stop) }
    @objc private func summary() { show(.details(false)) }
    @objc private func details() { show(.details(true)) }
    @objc private func main() { Windows.model.send(.open) }

    /// The app also runs without a window, and these change what the window shows.
    private func show(_ action: Action) {
        Windows.model.send(action)
        Windows.model.send(.open)
    }

    @objc private func clearMemory() {
        Windows.open()
        Windows.model.confirmsClear = true
    }
}
