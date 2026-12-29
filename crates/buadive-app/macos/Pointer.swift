// The agent's own pointer and the name of what it is doing. The real pointer stays where it is.
import AppKit
import QuartzCore
import SwiftUI

/// A spring from one place to the next. A new target keeps the speed of the way so far.
struct Flight {
    private(set) var from: CGPoint
    private(set) var to: CGPoint
    private var speed = CGVector.zero
    private var start: CFTimeInterval = 0
    private(set) var duration = 0.2

    init(at point: CGPoint) { (from, to) = (point, point) }

    /// At seven time constants a spring is within one percent of its target.
    private var rate: Double { 7 / duration }

    mutating func turn(to target: CGPoint, in seconds: Double, curved: Bool, now: CFTimeInterval) {
        let (point, way) = (point(at: now), speed(at: now))
        (from, to, start, duration, speed) = (point, target, now, max(0.03, seconds), way)
        let (dx, dy) = (target.x - point.x, target.y - point.y)
        let distance = hypot(dx, dy)
        guard curved, distance > 1 else { return }
        // A push to the side, so that it swings over like a hand.
        let push = min(48, distance * 0.085) * rate * M_E / distance
        speed.dx -= dy * push
        speed.dy += dx * push
    }

    func point(at now: CFTimeInterval) -> CGPoint {
        let time = max(0, now - start)
        let left = exp(-rate * time)
        let (a, b) = (from.x - to.x, from.y - to.y)
        return CGPoint(
            x: to.x + (a + (speed.dx + rate * a) * time) * left,
            y: to.y + (b + (speed.dy + rate * b) * time) * left)
    }

    private func speed(at now: CFTimeInterval) -> CGVector {
        let time = max(0, now - start)
        let left = exp(-rate * time)
        let (a, b) = (from.x - to.x, from.y - to.y)
        return CGVector(
            dx: (speed.dx - rate * (speed.dx + rate * a) * time) * left,
            dy: (speed.dy - rate * (speed.dy + rate * b) * time) * left)
    }

    func hasLanded(at now: CFTimeInterval) -> Bool { now - start >= duration }
    func isStill(at now: CFTimeInterval) -> Bool { now - start >= duration * 1.6 }
}

@MainActor @Observable
final class PointerModel {
    var label = ""
    var isShown = false
    /// The label moves over where it would leave the screen.
    var side = Side()
    var clicks = 0

    struct Side: Equatable {
        var left = false
        var above = false
    }
}

struct PointerView: View {
    let model: PointerModel
    /// The tip is in the middle, so the label can go to any side.
    static let size = CGSize(width: 600, height: 140)

    var body: some View {
        let side = model.side
        ZStack {
            Ring(clicks: model.clicks)
            Arrow()
                .keyframeAnimator(initialValue: 1.0, trigger: model.clicks) { arrow, scale in
                    arrow.scaleEffect(scale, anchor: .topLeading)
                } keyframes: { _ in
                    SpringKeyframe(Motion.calm ? 1 : 0.82, duration: 0.09)
                    SpringKeyframe(1, duration: 0.3, spring: .bouncy)
                }
                .offset(x: 12, y: 14)
            if !model.label.isEmpty {
                Text(model.label)
                    .font(.system(size: 13, weight: .medium))
                    .lineLimit(1)
                    .id(model.label)
                    .transition(Motion.content)
                    .padding(.horizontal, 12)
                    .frame(height: 28)
                    .modifier(FloatingGlass(shape: .capsule))
                    .frame(width: 254, alignment: side.left ? .trailing : .leading)
                    .offset(x: side.left ? -141 : 149, y: side.above ? -24 : 32)
                    .transition(.opacity)
            }
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .scaleEffect(model.isShown || Motion.calm ? 1 : 0.6)
        .blur(radius: model.isShown || Motion.calm ? 0 : 6)
        .opacity(model.isShown ? 1 : 0)
        .animation(Motion.resize, value: model.label)
        .animation(Motion.resize, value: side)
        .accessibilityHidden(true)
    }
}

private struct Arrow: View {
    var body: some View {
        ArrowShape()
            .fill(LinearGradient(colors: [.white, Color(white: 0.87)], startPoint: .top, endPoint: .bottom))
            .stroke(Color.black.opacity(0.78), style: StrokeStyle(lineWidth: 1.4, lineJoin: .round))
            .frame(width: 24, height: 28)
            .shadow(color: .black.opacity(0.28), radius: 3, y: 1.5)
    }
}

/// The outline the original app draws.
private struct ArrowShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: 0, y: 2))
        path.addQuadCurve(to: CGPoint(x: 2.5, y: 0.8), control: CGPoint(x: 0, y: -1))
        path.addLine(to: CGPoint(x: 22, y: 15))
        path.addQuadCurve(to: CGPoint(x: 20.5, y: 17.2), control: CGPoint(x: 24, y: 17))
        path.addLine(to: CGPoint(x: 13, y: 18))
        path.addQuadCurve(to: CGPoint(x: 10, y: 20), control: CGPoint(x: 11, y: 18))
        path.addLine(to: CGPoint(x: 5.5, y: 26))
        path.addQuadCurve(to: CGPoint(x: 2.8, y: 25), control: CGPoint(x: 3, y: 29))
        path.closeSubpath()
        return path
    }
}

/// Spreads from the tip once for every click.
private struct Ring: View {
    let clicks: Int

    var body: some View {
        Circle()
            .strokeBorder(.white, lineWidth: 2.5)
            .shadow(color: .black.opacity(0.35), radius: 1.5)
            .frame(width: 72, height: 72)
            .keyframeAnimator(initialValue: (size: 0.2, light: 0.0), trigger: clicks) { ring, now in
                ring.scaleEffect(now.size).opacity(now.light)
            } keyframes: { _ in
                KeyframeTrack(\.size) {
                    MoveKeyframe(Motion.calm ? 0.7 : 0.2)
                    CubicKeyframe(Motion.calm ? 0.7 : 1, duration: 0.4)
                }
                KeyframeTrack(\.light) {
                    MoveKeyframe(0.9)
                    CubicKeyframe(0, duration: 0.4)
                }
            }
    }
}

/// Moves the pointer's panel once for every frame of the display, and only while there is something to move.
@MainActor
final class Pointer: NSObject {
    static let shared = Pointer()
    private let model = PointerModel()
    private lazy var panel = Overlay.makePanel("BUADive Cursor", PointerView(model: model), size: PointerView.size)
    private var flight = Flight(at: .zero)
    private var link: CADisplayLink?
    private var clicks = false
    private var leaving: Task<Void, Never>?

    /// How long it stays after it has arrived.
    private static let stay = Duration.milliseconds(630)
    private static let fade = 0.2

    func glide(to point: CGPoint, in seconds: Double, label: String, clicks: Bool) {
        let now = CACurrentMediaTime()
        if !panel.isVisible || Motion.calm {
            let away = Motion.calm ? .zero : CGVector(dx: -76, dy: 40)
            flight = Flight(at: CGPoint(x: point.x + away.dx, y: point.y + away.dy))
        }
        flight.turn(to: point, in: seconds, curved: !Motion.calm, now: now)
        self.clicks = clicks
        if model.label != label { model.label = label }
        move(now)
    }

    func follow(_ point: CGPoint) {
        guard model.isShown else { return }
        let now = CACurrentMediaTime()
        flight.turn(to: point, in: 0.05, curved: false, now: now)
        move(now)
    }

    func hide() {
        guard model.isShown else { return }
        leaving?.cancel()
        withAnimation(.easeOut(duration: Self.fade)) { model.isShown = false }
        leaving = Task {
            try? await Task.sleep(for: .seconds(Self.fade + 0.05))
            guard !Task.isCancelled else { return }
            rest()
            panel.orderOut(nil)
        }
    }

    private func move(_ now: CFTimeInterval) {
        leaving?.cancel()
        place(at: now)
        turnLabel()
        if !model.isShown {
            panel.orderFrontRegardless()
            withAnimation(.smooth(duration: 0.18)) { model.isShown = true }
        }
        guard link == nil else { return }
        link = panel.contentView?.displayLink(target: self, selector: #selector(tick))
        link?.add(to: .main, forMode: .common)
    }

    private func rest() {
        link?.invalidate()
        link = nil
    }

    @objc private func tick(_ link: CADisplayLink) {
        let now = link.targetTimestamp
        place(at: now)
        if flight.hasLanded(at: now), clicks {
            clicks = false
            model.clicks += 1
        }
        guard flight.isStill(at: now) else { return }
        rest()
        // On its way out already.
        guard model.isShown else { return }
        leaving?.cancel()
        leaving = Task {
            try? await Task.sleep(for: Self.stay)
            if !Task.isCancelled { hide() }
        }
    }

    private func place(at now: CFTimeInterval) {
        let point = Overlay.flip(flight.point(at: now))
        panel.setFrameOrigin(CGPoint(x: point.x - PointerView.size.width / 2, y: point.y - PointerView.size.height / 2))
    }

    private func turnLabel() {
        // One point down, because a frame does not contain its own top edge.
        let point = Overlay.flip(CGPoint(x: flight.to.x, y: flight.to.y + 1))
        guard let screen = NSScreen.screens.first(where: { $0.frame.contains(point) })?.frame else { return }
        let side = PointerModel.Side(left: point.x > screen.maxX - 280, above: point.y < screen.minY + 58)
        if side != model.side { model.side = side }
    }
}

@MainActor @_cdecl("bua_pointer_glide")
func buaPointerGlide(_ x: Double, _ y: Double, _ seconds: Double, _ label: UnsafePointer<CChar>, _ clicks: Bool) {
    Pointer.shared.glide(to: CGPoint(x: x, y: y), in: seconds, label: String(cString: label), clicks: clicks)
}

@MainActor @_cdecl("bua_pointer_follow")
func buaPointerFollow(_ x: Double, _ y: Double) { Pointer.shared.follow(CGPoint(x: x, y: y)) }

@MainActor @_cdecl("bua_pointer_hide")
func buaPointerHide() { Pointer.shared.hide() }
