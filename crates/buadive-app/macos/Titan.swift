// Titan's face. Dark metal in the dark, white stone in the light, and the eyes do the talking.
import SwiftUI

/// What he and the page behind him are made of.
@MainActor
enum Stone {
    /// Drawn once. The grain is finer than anyone looks for, but without it the stone is plastic.
    static let grain: CGImage? = {
        let side = 900
        guard let context = CGContext(
            data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        context.setFillColor(gray: 0.866, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: side, height: side))
        for _ in 0..<24_000 {
            let isDark = Bool.random()
            context.setFillColor(gray: isDark ? 0 : 1, alpha: isDark ? .random(in: 0.02...0.12) : .random(in: 0.1...0.5))
            context.fillEllipse(in: CGRect(
                x: .random(in: 0..<Double(side)), y: .random(in: 0..<Double(side)),
                width: .random(in: 0.5...1.7), height: .random(in: 0.5...1.7)))
        }
        return context.makeImage()
    }()

    static var paint: AnyShapeStyle {
        grain.map { AnyShapeStyle(ImagePaint(image: Image(decorative: $0, scale: 1))) } ?? AnyShapeStyle(Color.hex(0xDDDDDC))
    }
}

/// The page itself. In the dark a little of the desktop shows through it.
struct Ground: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Group {
            if scheme == .dark {
                WindowGlass().overlay(Color.hex(0x09090A).opacity(0.90))
            } else {
                Rectangle().fill(Stone.paint)
            }
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }
}

/// The helmet without its eyes. It never changes, so it is drawn only once.
struct Shell: View, Equatable {
    let isDark: Bool
    let unit: CGFloat

    nonisolated static func == (a: Shell, b: Shell) -> Bool { a.isDark == b.isDark && a.unit == b.unit }

    var body: some View {
        let shape = Outline(path: Helmet.shell)
        if isDark {
            shape.fill(
                LinearGradient(
                    stops: [
                        .init(color: .hex(0x4D525C), location: 0), .init(color: .hex(0x2C2E36), location: 0.34),
                        .init(color: .hex(0x121317), location: 1),
                    ], startPoint: .top, endPoint: .bottom)
                .shadow(.inner(color: .black.opacity(0.75), radius: 56 * unit, y: -38 * unit))
                .shadow(.inner(color: .white.opacity(0.5), radius: 3 * unit, y: 3 * unit))
                .shadow(.inner(color: .white.opacity(0.10), radius: 25 * unit, y: 10 * unit)))
            .overlay {
                Outline(path: Helmet.ridge).stroke(
                    LinearGradient(colors: [.white.opacity(0), .white.opacity(0.32)], startPoint: .top, endPoint: .center),
                    lineWidth: 1.5 * unit)
            }
        } else {
            shape.fill(
                Stone.paint
                    .shadow(.inner(color: .white.opacity(0.95), radius: 5 * unit, x: 4 * unit, y: 6 * unit))
                    .shadow(.inner(color: .black.opacity(0.30), radius: 36 * unit, x: -15 * unit, y: -28 * unit)))
                .shadow(color: .black.opacity(0.36), radius: 21 * unit, x: 12 * unit, y: 20 * unit)
                .shadow(color: .black.opacity(0.28), radius: 3 * unit, x: 2 * unit, y: 3 * unit)
        }
    }
}

struct TitanFace: View {
    let height: CGFloat
    let director: Director
    /// How loud the person speaks, from 0 to 1.
    var voice = 0.0
    /// Always dark on the black of the notch.
    var isDark: Bool?
    @Environment(\.colorScheme) private var scheme
    /// The mood that the eyes show. They close before it changes.
    @State private var shown = Mood.asleep
    @State private var isShut = true
    @State private var isStartled = false
    @State private var sweep = 1.0
    @State private var middle = CGPoint.zero
    @State private var glance = CGPoint.zero

    private var dark: Bool { isDark ?? (scheme == .dark) }
    private var unit: CGFloat { height / Helmet.size.height }

    private var gaze: Gaze {
        if isShut { return .shut }
        if isStartled { return .startled }
        var gaze = shown.gaze
        if shown == .listening {
            gaze.open += voice * 0.35
            gaze.arch += voice * 0.45
        }
        return gaze
    }

    var body: some View {
        let look = CGPoint(x: max(-1, min(1, director.look.x + glance.x)), y: director.look.y + glance.y)
        KeyframeAnimator(initialValue: Pose(), trigger: director.turn) { pose in
            KeyframeAnimator(initialValue: 0.0, trigger: director.pokes) { dent in
                face(look)
                    .scaleEffect(x: 1 + dent * 0.05, y: 1 - dent * 0.07, anchor: .bottom)
            } keyframes: { _ in
                KeyframeTrack {
                    CubicKeyframe(Motion.calm ? 0 : 1, duration: Beat.press)
                    CubicKeyframe(Motion.calm ? 0 : -0.5, duration: 0.15)
                    SpringKeyframe(0, duration: 0.3, spring: .bouncy)
                }
            }
            .rotationEffect(.degrees(pose.turn), anchor: .bottom)
            .offset(y: pose.drop * unit)
        } keyframes: { _ in
            let act = Motion.calm ? Act.still : Act(director.mood)
            KeyframeTrack(\.drop) {
                for step in act.drops { CubicKeyframe(step, duration: 0.13) }
                SpringKeyframe(0, duration: 0.35, spring: .bouncy)
            }
            KeyframeTrack(\.turn) {
                for step in act.turns { CubicKeyframe(step, duration: 0.085) }
                SpringKeyframe(0, duration: 0.35, spring: .bouncy)
            }
        }
        // The head follows the eyes a little, and later than they do.
        .rotation3DEffect(.degrees(look.x * 5), axis: (0, 1, 0), perspective: 0.4)
        .rotation3DEffect(.degrees(-look.y * 3), axis: (1, 0, 0), perspective: 0.4)
        .animation(.spring(duration: 0.7, bounce: 0.12), value: look)
        .frame(width: height * Helmet.ratio, height: height)
        .onGeometryChange(for: CGPoint.self) { CGPoint(x: $0.frame(in: .global).midX, y: $0.frame(in: .global).midY) } action: { middle = $0 }
        .task(id: director.turn) { await change() }
        .task(id: director.pokes) { await flinch() }
        .accessibilityElement()
        .accessibilityLabel("Titan. \(director.mood.name)")
    }

    private func face(_ look: CGPoint) -> some View {
        let eyes = EyeShape(gaze: gaze, look: look)
        return ZStack {
            ZStack {
                Outline(path: Helmet.inside).fill(dark ? Color.hex(0x030408) : .hex(0x1A1B1D))
                EyeLight(shape: eyes, mood: shown, unit: unit, strength: isShut ? 0.2 : 1 + voice * 0.4)
                    .mask { Outline(path: Helmet.inside).fill(.black) }
            }
            .animation(.easeOut(duration: 0.14), value: look)
            Shell(isDark: dark, unit: unit).equatable()
            light
        }
        .contentShape(Outline(path: Helmet.shell.union(Helmet.inside)))
        .onTapGesture { director.poke() }
    }

    /// What the eyes throw on the metal, and the light that runs over it when the mood changes.
    private var light: some View {
        let start = director.from.map { CGSize(width: $0.x - middle.x, height: $0.y - middle.y) } ?? .zero
        return Outline(path: Helmet.inside).stroke(shown.glow, lineWidth: 26 * unit).blur(radius: 18 * unit)
            .opacity(isShut || shown == .asleep ? 0 : dark ? 0.34 + voice * 0.3 : 0.16 + voice * 0.2)
            .frame(width: height * Helmet.ratio, height: height)
            .overlay {
                Circle()
                    .fill(RadialGradient(
                        stops: [
                            .init(color: director.mood.glow.opacity(0), location: 0.45),
                            .init(color: director.mood.glow.mix(with: .white, by: 0.35), location: 0.82),
                            .init(color: director.mood.glow.opacity(0), location: 1),
                        ], center: .center, startRadius: 0, endRadius: height))
                    .frame(width: height * 2, height: height * 2)
                    .scaleEffect(0.05 + sweep * 1.3)
                    .offset(start)
                    .opacity((1 - sweep) * (dark ? 0.75 : 0.55))
            }
        .mask { Outline(path: Helmet.shell).fill(.black) }
        .allowsHitTesting(false)
    }

    /// He closes his eyes, the light runs to him, and they open in the new color. After that he just lives.
    private func change() async {
        let next = director.mood
        glance = .zero
        guard !Motion.calm else {
            (shown, isShut) = (next, false)
            return
        }
        withAnimation(.easeOut(duration: Beat.press)) { isShut = true }
        if director.turn > 0 {
            sweep = 0
            withAnimation(Beat.travel(Beat.sweep)) { sweep = 1 }
        }
        try? await Task.sleep(for: .seconds(director.turn > 0 ? 0.17 : 0.45))
        guard !Task.isCancelled else { return }
        shown = next
        withAnimation(Beat.alive(Beat.big)) { isShut = false }
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(next == .working ? 1.25 : .random(in: 3...6)))
            guard !Task.isCancelled else { return }
            // While he works he reads from side to side.
            if next == .working { glance = CGPoint(x: glance.x > 0 ? -0.8 : 0.8, y: 0.25) }
            withAnimation(.easeOut(duration: Beat.press)) { isShut = true }
            try? await Task.sleep(for: .seconds(0.10))
            withAnimation(.easeOut(duration: 0.16)) { isShut = false }
        }
    }

    private func flinch() async {
        guard director.pokes > 0, !Motion.calm else { return }
        withAnimation(Beat.alive(Beat.small)) { isStartled = true }
        try? await Task.sleep(for: .seconds(0.75))
        withAnimation(Beat.alive(Beat.big)) { isStartled = false }
    }
}

private struct Pose {
    var drop: CGFloat = 0
    var turn = 0.0
}

/// What the head does when a mood begins: points down and degrees, one after the other.
private struct Act {
    var drops: [CGFloat] = [0, 0]
    var turns: [Double] = [0, 0]

    static let still = Act(drops: [0], turns: [0])

    private init(drops: [CGFloat], turns: [Double]) { (self.drops, self.turns) = (drops, turns) }

    init(_ mood: Mood) {
        self = switch mood {
        case .listening: Act(drops: [10, -20], turns: [0, 1.6, 2.4])
        case .working: Act(drops: [-8, 24], turns: [0])
        case .done: Act(drops: [26, -4, 18], turns: [0])
        case .stopped: Act(drops: [8], turns: [-2.6, 2.6, -2, 1.4])
        case .ready: Act(drops: [12, -10], turns: [0])
        case .asleep: Act(drops: [30], turns: [0])
        }
    }
}

/// He fills the page while there is nothing to do, and moves to the top of it for a task.
struct Presence: View {
    let model: WindowModel
    static let small: CGFloat = 92
    /// The room that he leaves free above a task.
    static let header: CGFloat = 110
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { box in
            let isTask = model.state.run != nil, size = box.size
            let big = min(size.height * (scheme == .dark ? 1.16 : 1.0), size.width * 1.24)
            TitanFace(height: big, director: model.director, voice: model.level)
                .scaleEffect(isTask ? Self.small / big : 1)
                .position(x: size.width / 2, y: isTask ? 10 + Self.small / 2 : size.height / 2 + size.height * 0.035)
                .animation(Motion.calm ? nil : Beat.travel(0.62), value: isTask)
        }
    }
}
