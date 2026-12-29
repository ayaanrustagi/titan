import AppKit
import CoreImage
import Metal
import QuartzCore
import SwiftUI

/// Pictures of the window for `buadive snap`. Core Animation draws them straight into an image, glass
/// included, so nothing appears on the screen and a locked screen does not matter.
@MainActor
enum Picture {
    private static let scale: CGFloat = 2
    private static let margin: CGFloat = 40

    static func take(_ state: WindowState, page: String, dark: Bool, path: String) -> Bool {
        let model = WindowModel()
        model.show(state)
        return take(content(page, model), dark: dark, path: path)
    }

    static func take(_ page: (view: AnyView, size: CGSize?, corner: CGFloat), dark: Bool, path: String) -> Bool {
        NSApplication.shared.setActivationPolicy(.accessory)
        let look = NSAppearance(named: dark ? .darkAqua : .aqua)
        NSApp.appearance = look
        let host = NSHostingView(rootView: page.view.environment(\.controlActiveState, .key).environment(\.appearsActive, true))
        let size = page.size ?? host.fittingSize
        let window = KeyWindow(contentRect: CGRect(origin: .zero, size: size), styleMask: .borderless, backing: .buffered, defer: false)
        window.isOpaque = false
        window.backgroundColor = .clear
        window.appearance = look
        window.contentView = host
        window.setFrameOrigin(CGPoint(x: -20_000, y: -20_000))
        window.orderFrontRegardless()
        settle(1.6)
        window.contentView = NSView()
        defer { window.close() }
        guard let layer = host.layer, let image = render(layer, size, corner: page.corner, dark: dark),
              let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
        else { return false }
        return (try? png.write(to: URL(fileURLWithPath: path))) != nil
    }

    private static func content(_ page: String, _ model: WindowModel) -> (view: AnyView, size: CGSize?, corner: CGFloat) {
        let settings: SettingsPage? = switch page {
        case "models": .model
        case "general": .general
        case "voice": .voice
        case "permissions": .permissions
        case "providers", "accounts", "add-provider": .account
        case "controls", "updates": .advanced
        default: nil
        }
        if page == "question" { return (AnyView(QuestionView(model: .sample)), CGSize(width: 432, height: 212), 0) }
        if let settings { return (AnyView(SettingsPane(page: settings, model: model)), nil, 20) }
        if model.state.setup != nil { return (AnyView(WelcomeView(model: model).background { WindowGlass() }), nil, 26) }
        return (AnyView(MainWindow(model: model)), CGSize(width: 1040, height: 700), 26)
    }

    private static func render(_ layer: CALayer, _ size: CGSize, corner: CGFloat, dark: Bool) -> CGImage? {
        let area = CGRect(
            x: 0, y: 0, width: (size.width + margin * 2) * scale, height: (size.height + margin * 2) * scale)
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else { return nil }
        let about = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .bgra8Unorm, width: Int(area.width), height: Int(area.height), mipmapped: false)
        about.usage = [.renderTarget, .shaderRead, .shaderWrite]
        about.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: about) else { return nil }

        let back = CALayer()
        back.frame = area
        let desktop = ImageRenderer(content: Backdrop(dark: dark).frame(width: area.width, height: area.height))
        back.contents = desktop.cgImage
        let frame = CALayer()
        frame.frame = area.insetBy(dx: margin * scale, dy: margin * scale)
        frame.cornerRadius = corner * scale
        frame.cornerCurve = .continuous
        frame.masksToBounds = true
        back.addSublayer(frame)
        layer.anchorPoint = .zero
        layer.position = .zero
        layer.setAffineTransform(CGAffineTransform(scaleX: scale, y: scale))
        frame.addSublayer(layer)

        let renderer = CARenderer(mtlTexture: texture, options: [kCARendererMetalCommandQueue: queue])
        renderer.layer = back
        renderer.bounds = area
        CATransaction.flush()
        for _ in 0..<3 {
            renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
            renderer.addUpdate(area)
            renderer.render()
            renderer.endFrame()
            settle(0.1)
        }
        if let wait = queue.makeCommandBuffer() {
            wait.commit()
            wait.waitUntilCompleted()
        }
        guard let image = CIImage(mtlTexture: texture, options: [.colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!])
        else { return nil }
        return CIContext().createCGImage(image, from: image.extent)
    }

    /// Lets the page lay itself out and its animations finish.
    private static func settle(_ seconds: TimeInterval) {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
    }
}

extension QuestionModel {
    fileprivate static var sample: QuestionModel {
        let model = QuestionModel()
        model.question = Question(
            action: "Typing", target: "Ann — Messages",
            detail: .init(
                y: 66, height: 56, padding: 10, noteHeight: 20,
                start: ["I’m running about ten minutes late, sorry!"], note: "Then presses Enter"),
            hint: "Say “yes” or “no”", hover: "allow",
            buttons: [
                .init(id: "all", x: 18, y: 166, width: 164, height: 30), .init(id: "deny", x: 222, y: 166, width: 100, height: 30),
                .init(id: "allow", x: 332, y: 166, width: 82, height: 30),
            ])
        return model
    }
}

/// Controls look switched off in a window that does not have the keyboard.
private final class KeyWindow: NSWindow {
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
}

/// Stands in for a desktop picture.
private struct Backdrop: View {
    let dark: Bool

    var body: some View {
        MeshGradient(width: 3, height: 3, points: [
            [0, 0], [0.5, 0], [1, 0], [0, 0.5], [0.62, 0.42], [1, 0.5], [0, 1], [0.4, 1], [1, 1],
        ], colors: [
            .init(red: 0.10, green: 0.30, blue: 0.62), .init(red: 0.20, green: 0.52, blue: 0.80), .init(red: 0.95, green: 0.72, blue: 0.55),
            .init(red: 0.12, green: 0.42, blue: 0.60), .init(red: 0.55, green: 0.62, blue: 0.78), .init(red: 0.92, green: 0.50, blue: 0.46),
            .init(red: 0.06, green: 0.20, blue: 0.34), .init(red: 0.16, green: 0.44, blue: 0.50), .init(red: 0.40, green: 0.30, blue: 0.52),
        ])
        .brightness(dark ? -0.18 : 0)
    }
}
