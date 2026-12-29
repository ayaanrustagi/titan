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

    /// The logo's dark tile is not quite black, so it would show as a square on the notch.
    /// The arrow is fully blue, which makes the blue channel its exact outline.
    static func logo(_ rgba: UnsafePointer<UInt8>, side: Int) -> CGImage? {
        let tile = 11.0
        var pixels = [UInt8](UnsafeBufferPointer(start: rgba, count: side * side * 4))
        for i in stride(from: 0, to: pixels.count, by: 4) {
            let cover = max(0, (Double(pixels[i + 2]) - tile) / (255 - tile)) * Double(pixels[i + 3]) / 255
            // Red and green lose the tile's share, which leaves them ready for a premultiplied image.
            for channel in 0..<2 {
                let own = Double(pixels[i + channel]) - 9 * (1 - cover)
                pixels[i + channel] = UInt8(min(cover * 255, max(0, own)))
            }
            pixels[i + 2] = UInt8(cover * 255)
            pixels[i + 3] = UInt8(cover * 255)
        }
        guard let provider = CGDataProvider(data: Data(pixels) as CFData) else { return nil }
        return CGImage(
            width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: side * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    }

    static func decode(_ json: UnsafePointer<CChar>) -> IslandState? {
        try? JSONDecoder().decode(IslandState.self, from: Data(String(cString: json).utf8))
    }

    /// A picture of one state, for `buadive snap --tab notch`.
    static func picture(_ state: IslandState, place: Place, path: String) -> Bool {
        let sample = IslandModel()
        sample.move(to: place)
        sample.show(state)
        sample.hear([0.3, 0.4, 0.3, 0.7, 0.8, 0.6, 1, 0.9, 0.8, 0.5, 0.7, 0.6, 0.3, 0.4, 0.3, 0.2])
        let m = sample.metrics
        let size = CGSize(width: m.width + 60, height: m.height + (place.floating ? place.inset : 0) + 24)
        return Picture.take((AnyView(IslandView(model: sample)), size, 0), dark: true, path: path)
    }
}

@MainActor @_cdecl("bua_notch_start")
func buaNotchStart(_ rgba: UnsafePointer<UInt8>, _ side: Int32, _ callback: @escaping IslandCallback) {
    Logo.image = Island.logo(rgba, side: Int(side))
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

/// `x`, `top` and `width` describe the screen in AppKit's coordinates.
@MainActor @_cdecl("bua_notch_place")
func buaNotchPlace(
    _ x: Double, _ top: Double, _ width: Double,
    _ housingWidth: Double, _ housingHeight: Double, _ floating: Bool, _ inset: Double
) {
    guard let panel = Island.panel else { return }
    let frame = CGRect(
        x: x + (width - Island.room.width) / 2, y: top - Island.room.height,
        width: Island.room.width, height: Island.room.height)
    if panel.frame != frame { panel.setFrame(frame, display: true) }
    Island.model.move(to: Place(
        housing: CGSize(width: housingWidth, height: housingHeight), floating: floating, inset: inset))
}

@MainActor @_cdecl("bua_notch_picture")
func buaNotchPicture(
    _ rgba: UnsafePointer<UInt8>, _ side: Int32, _ json: UnsafePointer<CChar>, _ path: UnsafePointer<CChar>,
    _ housingWidth: Double, _ housingHeight: Double, _ floating: Bool
) -> Bool {
    Logo.image = Island.logo(rgba, side: Int(side))
    guard let state = Island.decode(json) else { return false }
    let place = Place(
        housing: CGSize(width: housingWidth, height: housingHeight), floating: floating, inset: floating ? 12 : 0)
    return Island.picture(state, place: place, path: String(cString: path))
}
