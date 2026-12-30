// The materials the window is made of.
import AppKit
import SwiftUI

extension View {
    /// A sheet of Liquid Glass that lies on the window.
    func glassSheet(_ radius: CGFloat = 18, tint: Color? = nil) -> some View {
        glassEffect(tint.map { .regular.tint($0) } ?? .regular, in: .rect(cornerRadius: radius, style: .continuous))
    }
}

/// The desktop shows through the window, softened. Solid for people who turned transparency off.
struct WindowGlass: View {
    @Environment(\.accessibilityReduceTransparency) private var solid

    var body: some View {
        Group {
            if solid {
                Color(nsColor: .windowBackgroundColor)
            } else {
                BehindWindow()
            }
        }
        .ignoresSafeArea()
    }
}

private struct BehindWindow: NSViewRepresentable {
    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        view.material = .hudWindow
        view.blendingMode = .behindWindow
        view.state = .active
        return view
    }

    func updateNSView(_ view: NSVisualEffectView, context: Context) {}
}

/// A round drop of glass with one symbol in it.
struct GlassDrop: View {
    let title: String
    let symbol: String
    var tint: Color?
    var size: CGFloat = 42
    /// Is told where the drop is in the window, so that what it opens can come out of it.
    let action: (CGPoint) -> Void
    @Environment(\.isEnabled) private var isEnabled
    @State private var spot = CGPoint.zero

    var body: some View {
        Button { action(spot) } label: {
            Image(systemName: symbol)
                .font(.system(size: size * 0.38, weight: .semibold))
                .foregroundStyle(style)
                .contentTransition(.symbolEffect(.replace))
                .frame(width: size, height: size)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .onGeometryChange(for: CGPoint.self) { box in
            let frame = box.frame(in: .global)
            return CGPoint(x: frame.midX, y: frame.midY)
        } action: { spot = $0 }
        .background(isEnabled ? tint ?? .clear : .clear, in: .circle)
        .glassEffect((isEnabled && tint != nil ? Glass.clear : .regular).interactive(), in: .circle)
        .accessibilityLabel(title)
        .help(title)
    }

    private var style: AnyShapeStyle {
        guard isEnabled else { return AnyShapeStyle(.tertiary) }
        return tint == nil ? AnyShapeStyle(.primary) : AnyShapeStyle(.white)
    }
}

extension Color {
    /// White, or black when the accent color is as bright as yellow.
    static var onAccent: Color {
        guard let accent = NSColor.controlAccentColor.usingColorSpace(.sRGB) else { return .white }
        let light = 0.2126 * accent.redComponent + 0.7152 * accent.greenComponent + 0.0722 * accent.blueComponent
        return light > 0.7 ? .black : .white
    }
}
