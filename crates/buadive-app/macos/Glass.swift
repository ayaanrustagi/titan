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

/// The ribbon of light from the original app's opening. It gives the glass something to bend.
struct Ribbon: View {
    /// From 0 to 1 while it opens.
    var reveal: Double

    private static let lines = 56
    private static let stops: [(CGFloat, Color)] = [
        (0, Color(red: 0.79, green: 0.50, blue: 0.99).opacity(0)),
        (0.23, Color(red: 0.66, green: 0.45, blue: 0.98)),
        (0.44, Color(red: 1.00, green: 0.62, blue: 0.77)),
        (0.54, Color(red: 1.00, green: 0.80, blue: 0.57)),
        (0.68, Color(red: 0.95, green: 0.55, blue: 0.76)),
        (0.83, Color(red: 0.47, green: 0.91, blue: 0.81)),
        (1, Color(red: 0.47, green: 0.92, blue: 0.83).opacity(0)),
    ]

    var body: some View {
        Canvas { context, size in
            let scale = CGSize(width: size.width / 1400, height: size.height / 400)
            let shading = GraphicsContext.Shading.linearGradient(
                Gradient(stops: Self.stops.map { .init(color: $0.1, location: $0.0) }),
                startPoint: .zero, endPoint: CGPoint(x: size.width, y: 0))
            for line in 0..<Self.lines {
                let u = CGFloat(line) / CGFloat(Self.lines - 1)
                var path = Path()
                path.move(to: CGPoint(x: 0, y: 220))
                path.addCurve(
                    to: CGPoint(x: 667, y: 224 - 45 * u),
                    control1: CGPoint(x: 280, y: 130 + 175 * u), control2: CGPoint(x: 415, y: 490 - 510 * u))
                path.addCurve(
                    to: CGPoint(x: 1400, y: 182),
                    control1: CGPoint(x: 970, y: -105 + 478 * u), control2: CGPoint(x: 1050, y: 337 - 144 * u))
                context.opacity = 0.14 + 0.52 * pow(sin(Double(u) * .pi), 3)
                context.stroke(
                    path.applying(CGAffineTransform(scaleX: scale.width, y: scale.height)), with: shading, lineWidth: 1.2)
            }
        }
        .aspectRatio(3.5, contentMode: .fit)
        .scaleEffect(x: 0.6 + 0.4 * reveal)
        .opacity(reveal)
        .accessibilityHidden(true)
    }
}

/// The app's arrow inside a drop of clear glass, with the ribbon running behind it.
struct Emblem: View {
    let size: CGFloat
    @State private var reveal = 0.0

    var body: some View {
        ZStack {
            Ribbon(reveal: reveal).frame(width: size * 6.4)
            Logo(size: size * 0.66)
                .shadow(color: .black.opacity(0.25), radius: 6, y: 3)
                .frame(width: size, height: size)
                .glassEffect(.clear, in: .rect(cornerRadius: size * 0.27, style: .continuous))
                .scaleEffect(0.86 + 0.14 * reveal)
        }
        .frame(height: size * 1.8)
        .onAppear { withAnimation(Motion.calm ? nil : .smooth(duration: 1.25)) { reveal = 1 } }
    }
}

/// A round drop of glass with one symbol in it.
struct GlassDrop: View {
    let title: String
    let symbol: String
    var tint: Color?
    var size: CGFloat = 42
    let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: size * 0.38, weight: .semibold))
                .foregroundStyle(style)
                .contentTransition(.symbolEffect(.replace))
                .frame(width: size, height: size)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .glassEffect(.regular.tint(isEnabled ? tint : nil).interactive(), in: .circle)
        .accessibilityLabel(title)
        .help(title)
    }

    private var style: AnyShapeStyle {
        guard isEnabled else { return AnyShapeStyle(.tertiary) }
        guard let tint else { return AnyShapeStyle(.primary) }
        return AnyShapeStyle(tint == .accentColor ? Color.onAccent : .white)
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
