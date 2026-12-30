// The outline of the helmet and of the eyes, from scripts/draw-logo.py, in a box of 628 by 768.
import SwiftUI

enum Helmet {
    static let size = CGSize(width: 628, height: 768)
    static let ratio = size.width / size.height

    private static func both(_ draw: (inout Path) -> Void) -> Path {
        var right = Path()
        draw(&right)
        right.closeSubpath()
        return right.union(right.applying(CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: 1024, ty: 0)))
            .applying(CGAffineTransform(translationX: -198, y: -150))
    }

    private static let bowl = both { p in
        p.move(to: .init(x: 511, y: 150))
        p.addLine(to: .init(x: 512, y: 150))
        p.addCurve(to: .init(x: 826, y: 470), control1: .init(x: 716, y: 150), control2: .init(x: 826, y: 290))
        p.addCurve(to: .init(x: 752, y: 776), control1: .init(x: 826, y: 600), control2: .init(x: 806, y: 690))
        p.addCurve(to: .init(x: 590, y: 918), control1: .init(x: 706, y: 846), control2: .init(x: 650, y: 890))
        p.addLine(to: .init(x: 511, y: 918))
    }

    private static func opening(_ end: CGFloat) -> Path {
        both { p in
            p.move(to: .init(x: 511, y: 512))
            p.addLine(to: .init(x: 512, y: 512))
            p.addCurve(to: .init(x: 764, y: 420), control1: .init(x: 566, y: 500), control2: .init(x: 668, y: 456))
            p.addCurve(to: .init(x: 650, y: 604), control1: .init(x: 770, y: 512), control2: .init(x: 726, y: 590))
            p.addCurve(to: .init(x: 572, y: 684), control1: .init(x: 596, y: 614), control2: .init(x: 574, y: 636))
            p.addLine(to: .init(x: 568, y: end))
            p.addLine(to: .init(x: 511, y: end))
        }
    }

    private static func soft(_ path: Path, _ radius: CGFloat) -> Path {
        let line = StrokeStyle(lineWidth: radius * 2, lineCap: .round, lineJoin: .round)
        let core = path.subtracting(path.strokedPath(line))
        return core.union(core.strokedPath(line))
    }

    static let shell = soft(bowl.subtracting(opening(1200)), 9)
    /// The dark inside.
    static let inside = soft(opening(918), 6)
    static let ridge = Path { p in
        p.move(to: .init(x: 314, y: 0))
        p.addLine(to: .init(x: 314, y: 350))
    }
}

/// Scales a path that was drawn for the helmet's box.
struct Outline: Shape {
    let path: Path

    func path(in rect: CGRect) -> Path {
        path.applying(CGAffineTransform(scaleX: rect.width / Helmet.size.width, y: rect.height / Helmet.size.height))
    }
}

struct EyeShape: Shape {
    var gaze: Gaze
    var look = CGPoint.zero
    /// How far apart they are. In the notch they move closer together.
    var gap: CGFloat = 208
    var box = CGRect(origin: .zero, size: Helmet.size)

    var animatableData: AnimatablePair<
        AnimatablePair<CGFloat, CGFloat>, AnimatablePair<AnimatablePair<CGFloat, CGFloat>, CGPoint.AnimatableData>
    > {
        get { .init(.init(gaze.open, gaze.arch), .init(.init(gaze.level, gaze.smile), look.animatableData)) }
        set {
            gaze = Gaze(
                open: newValue.first.first, arch: newValue.first.second,
                level: newValue.second.first.first, smile: newValue.second.first.second)
            look.animatableData = newValue.second.second
        }
    }

    func path(in rect: CGRect) -> Path {
        // From the inner corner at the nose to the outer one below the brow.
        let inner = CGPoint(x: gap / 2, y: 356 - gaze.level), outer = CGPoint(x: gap / 2 + 130, y: 300 + gaze.level)
        /// A point `x` from the inner corner, and `down` below the line between both.
        func spot(_ x: CGFloat, _ down: CGFloat) -> CGPoint {
            CGPoint(x: inner.x + x, y: inner.y + (outer.y - inner.y) * x / 130 + down)
        }
        let low = gaze.open * (1 - gaze.smile) - 0.16 * gaze.smile
        var right = Path()
        right.move(to: outer)
        right.addQuadCurve(to: inner, control: spot(62, -56 * gaze.arch))
        right.addQuadCurve(to: spot(102, 58 * low), control: spot(48, 56 * low))
        right.addQuadCurve(to: outer, control: spot(128, 35 * low))
        right.closeSubpath()
        // Even a closed eye is a line of light.
        right = right.union(right.strokedPath(StrokeStyle(lineWidth: 5, lineCap: .round, lineJoin: .round)))
        let pair = right.union(right.applying(CGAffineTransform(scaleX: -1, y: 1)))
        let scale = rect.width / box.width
        return pair.applying(
            CGAffineTransform(translationX: rect.minX, y: rect.minY).scaledBy(x: scale, y: scale)
                .translatedBy(x: 314 + look.x * 13 - box.minX, y: look.y * 10 - box.minY))
    }
}

/// Light that is white in the middle and colored around it.
struct EyeLight: View {
    let shape: EyeShape
    let mood: Mood
    /// Points on the screen for one of the drawing.
    let unit: CGFloat
    var strength = 1.0

    var body: some View {
        ZStack {
            shape.fill(mood.glow).blur(radius: 58 * unit).opacity(0.9 * strength)
            shape.fill(mood.glow).blur(radius: 20 * unit)
            shape.fill(mood.core).blur(radius: 5 * unit)
            shape.fill(.white).blur(radius: 1.2 * unit)
        }
        .opacity(mood == .asleep ? 0.55 : 1)
    }
}
