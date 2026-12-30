import AppKit

/// Pictures that the page shows and that are made before it: the wallpapers and one icon in every style.
@MainActor
enum Pictures {
    static var folder = ""

    static func wall(dark: Bool) -> NSImage { named(dark ? "night" : "day") }
    static func sample(_ theme: String) -> NSImage { named("icon-\(theme)") }
    static func named(_ name: String) -> NSImage { NSImage(contentsOfFile: "\(folder)/\(name).png") ?? NSImage() }

    /// The style of the icons belongs to the whole process, so the tool runs once for each of them.
    static func saveSample(theme: String) {
        let side = 128
        guard let picture = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
            let context = NSGraphicsContext(bitmapImageRep: picture) else { return }
        NSGraphicsContext.current = context
        NSWorkspace.shared.icon(forFile: "/System/Library/CoreServices/Finder.app")
            .draw(in: NSRect(x: 0, y: 0, width: side, height: side))
        Renderer.save(picture.cgImage, "\(folder)/icon-\(theme).png")
    }
}
