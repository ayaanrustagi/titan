// The C functions that notch/macos.rs calls. All of them run on the main thread.
import AppKit
import SwiftUI

typealias IslandCallback = @convention(c) (Int32) -> Void

final class IslandHost: NSHostingView<IslandView> {
    var toggleMode: () -> Void = {}

    // The app is usually in the background, so the first click has to count.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func rightMouseUp(with event: NSEvent) { toggleMode() }
}

@MainActor
enum Island {
    static let model = IslandModel()
    static var panel: NSPanel?
    /// Room for the largest notch, its overshoot, and the gap above a floating one.
    static let room = CGSize(width: 640, height: 260)
    /// Beside another island it also needs the space that one takes when it opens.
    static let wideRoom = CGSize(width: 1100, height: 860)
    /// From the first such island on, or he would be cut off on his way back from it.
    static var isWide = false
    static var neighbour: Neighbour?

    static func makePanel() -> NSPanel {
        let panel = NSPanel(
            contentRect: CGRect(origin: .zero, size: room),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.title = "BUADive Dynamic Notch"
        panel.isReleasedWhenClosed = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.hidesOnDeactivate = false
        panel.level = NSWindow.Level(rawValue: 1000)
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        // `ignoresMouseEvents` stays untouched on purpose: until it is set, the window server
        // lets clicks through wherever the panel is transparent.
        let host = IslandHost(rootView: IslandView(model: model))
        host.sizingOptions = []
        host.safeAreaRegions = []
        host.toggleMode = { model.send(.toggleMode) }
        panel.contentView = host
        return panel
    }

    static func decode(_ json: UnsafePointer<CChar>) -> IslandState? {
        try? JSONDecoder().decode(IslandState.self, from: Data(String(cString: json).utf8))
    }

    /// A picture of one state, for `buadive snap --tab notch`.
    static func picture(_ state: IslandState, place: Place, path: String) -> Bool {
        let place = beside(place)
        let sample = IslandModel()
        sample.move(to: place)
        sample.show(state)
        sample.hear([0.3, 0.4, 0.3, 0.7, 0.8, 0.6, 1, 0.9, 0.8, 0.5, 0.7, 0.6, 0.3, 0.4, 0.3, 0.2])
        let m = sample.metrics
        guard let other = place.neighbour else {
            let size = CGSize(width: m.width + 60, height: m.height + (place.floating ? place.inset : 0) + 24)
            return Picture.take((AnyView(IslandView(model: sample)), size, 0), dark: true, path: path)
        }
        // A plain black shape stands in for the other island.
        let both = ZStack(alignment: .top) {
            IslandShape(corner: 11, top: 0, flare: 0).fill(.black)
                .frame(width: other.right - other.left, height: other.bottom)
                .offset(x: (other.left + other.right) / 2)
            IslandView(model: sample)
        }
        let size = CGSize(width: 620, height: max(other.bottom, m.seat.point.y + m.height) + 24)
        return Picture.take((AnyView(both), size, 0), dark: true, path: path)
    }

    /// The same place, next to the other island if there is one.
    static func beside(_ place: Place) -> Place {
        var place = place
        place.neighbour = neighbour
        return place
    }
}

@MainActor @_cdecl("bua_notch_start")
func buaNotchStart(_ callback: @escaping IslandCallback) {
    Island.model.send = { callback($0.rawValue) }
    if Island.panel == nil { Island.panel = Island.makePanel() }
}

@MainActor @_cdecl("bua_notch_show")
func buaNotchShow(_ json: UnsafePointer<CChar>) -> Bool {
    guard let state = Island.decode(json), let panel = Island.panel else { return false }
    Island.model.show(state)
    if !panel.isVisible { panel.orderFrontRegardless() }
    return true
}

@MainActor @_cdecl("bua_notch_hide")
func buaNotchHide() {
    Island.panel?.orderOut(nil)
}

@MainActor @_cdecl("bua_notch_hear")
func buaNotchHear(_ bands: UnsafePointer<Float>, _ count: Int32) {
    Island.model.hear(Array(UnsafeBufferPointer(start: bands, count: Int(count))))
}

/// Another app's island, from the middle of the screen's top edge. `bottom` is zero if there is none.
@MainActor @_cdecl("bua_notch_beside")
func buaNotchBeside(
    _ left: Double, _ right: Double, _ bottom: Double, _ room: Double, _ row: Double, _ floor: Double
) {
    Island.neighbour = bottom <= 0 ? nil : Neighbour(
        left: left, right: right, bottom: bottom, room: room, row: row, floor: min(floor, Island.wideRoom.height))
    if Island.neighbour != nil { Island.isWide = true }
}

/// `x`, `top` and `width` describe the screen in AppKit's coordinates.
@MainActor @_cdecl("bua_notch_place")
func buaNotchPlace(
    _ x: Double, _ top: Double, _ width: Double,
    _ housingWidth: Double, _ housingHeight: Double, _ floating: Bool, _ inset: Double
) {
    guard let panel = Island.panel else { return }
    let room = Island.isWide ? Island.wideRoom : Island.room
    let frame = CGRect(x: x + (width - room.width) / 2, y: top - room.height, width: room.width, height: room.height)
    let isSameScreen = panel.frame.midX == frame.midX && panel.frame.maxY == frame.maxY
    if panel.frame != frame { panel.setFrame(frame, display: true) }
    let mouse = NSEvent.mouseLocation
    let place = Place(
        housing: CGSize(width: housingWidth, height: housingHeight), floating: floating, inset: inset)
    Island.model.move(
        to: Island.beside(place),
        pointer: isSameScreen ? CGPoint(x: mouse.x - frame.midX, y: frame.maxY - mouse.y) : nil)
}

@MainActor @_cdecl("bua_notch_picture")
func buaNotchPicture(
    _ json: UnsafePointer<CChar>, _ path: UnsafePointer<CChar>,
    _ housingWidth: Double, _ housingHeight: Double, _ floating: Bool
) -> Bool {
    guard let state = Island.decode(json) else { return false }
    let place = Place(
        housing: CGSize(width: housingWidth, height: housingHeight), floating: floating, inset: floating ? 12 : 0)
    return Island.picture(state, place: place, path: String(cString: path))
}
