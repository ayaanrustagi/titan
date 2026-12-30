import AppKit
import SwiftUI

/// Small pictures that move by themselves: the pointer, and the symbols in the island.
@MainActor
enum Marks {
    private static let symbolScale: CGFloat = 8
    private static let pointerScale = 10

    static func save(to folder: String) {
        // The same symbols as in the app. White here, the page gives them their colour.
        for name in ["cursorarrow.click", "checkmark"] {
            let view = Image(systemName: name)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 26, height: 26)
            let picture = ImageRenderer(content: view)
            picture.scale = symbolScale
            Renderer.save(picture.cgImage, "\(folder)/mark-\(name).png")
        }
        let arrow = NSCursor.arrow
        let best = arrow.image.representations.compactMap { $0 as? NSBitmapImageRep }
            .first { $0.pixelsWide == Int(arrow.image.size.width) * pointerScale }
        Renderer.save(best?.cgImage, "\(folder)/mark-pointer.png")
        print("pointer", arrow.image.size, "hot spot", arrow.hotSpot)
    }
}
