import AppKit
import CoreImage
import Metal
import QuartzCore

/// Draws layers of a hidden window straight into an image, glass included. Nothing appears on the screen.
@MainActor
enum Renderer {
    static let scale: CGFloat = 2
    private static let hidden = CGPoint(x: -20_000, y: -20_000)
    private static let passes = 4

    static func hide(_ window: NSWindow) {
        window.isReleasedWhenClosed = false
        window.setFrameOrigin(hidden)
        window.orderFrontRegardless()
        window.setFrameOrigin(hidden)
    }

    /// Lets a view lay itself out and its animations finish.
    static func settle(_ seconds: TimeInterval) {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
    }

    /// The whole window with its frame. A layer can be drawn in one place only, so the parts move to a new one.
    static func contents(of window: NSWindow) -> CALayer? {
        guard let frame = window.contentView?.superview?.layer else { return nil }
        let all = CALayer()
        all.frame = frame.bounds
        for part in frame.sublayers ?? [] { all.addSublayer(part) }
        return all
    }

    /// `backdrop` is what the glass sees. It is in the picture, unless `keepsBackdrop` is false.
    static func draw(_ layer: CALayer, size: CGSize, at origin: CGPoint = .zero, on backdrop: CGImage?, canvas: CGSize) -> CGImage? {
        let area = CGRect(x: 0, y: 0, width: canvas.width * scale, height: canvas.height * scale)
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue(),
              let texture = device.makeTexture(descriptor: target(area.size)) else { return nil }
        let back = CALayer()
        back.frame = area
        back.contents = backdrop
        back.contentsGravity = .resize
        layer.anchorPoint = .zero
        layer.position = CGPoint(x: origin.x * scale, y: area.height - (origin.y + size.height) * scale)
        layer.setAffineTransform(CGAffineTransform(scaleX: scale, y: scale))
        back.addSublayer(layer)

        let renderer = CARenderer(mtlTexture: texture, options: [kCARendererMetalCommandQueue: queue])
        renderer.layer = back
        renderer.bounds = area
        CATransaction.flush()
        for _ in 0..<passes {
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
        return CIContext().createCGImage(image, from: image.extent, format: .RGBA8, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)
    }

    static func save(_ image: CGImage?, _ path: String) {
        guard let image, let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else {
            fatalError("No picture for \(path)")
        }
        do { try png.write(to: URL(fileURLWithPath: path)) } catch { fatalError("Cannot write \(path): \(error)") }
        print("wrote", (path as NSString).lastPathComponent, image.width, image.height)
    }

    private static func target(_ size: CGSize) -> MTLTextureDescriptor {
        let about = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .bgra8Unorm, width: Int(size.width), height: Int(size.height), mipmapped: false)
        about.usage = [.renderTarget, .shaderRead, .shaderWrite]
        about.storageMode = .shared
        return about
    }
}
