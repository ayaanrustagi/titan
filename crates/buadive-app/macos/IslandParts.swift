import SwiftUI

extension Phase {
    var mood: Mood {
        switch self {
        case .listening, .speaking: .listening
        case .starting, .thinking, .verifying, .acting, .reading, .watching: .working
        case .done: .done
        case .network, .problem: .stopped
        case .muted: .asleep
        }
    }
}

/// Only his eyes. The black of the notch is the helmet.
struct Gazing: View {
    let mood: Mood
    let width: CGFloat
    var voice: CGFloat = 0
    @State private var shown = Mood.asleep
    @State private var isShut = true
    @State private var glance = CGPoint.zero

    private static let box = CGRect(x: 130, y: 262, width: 368, height: 150)

    var body: some View {
        var gaze = isShut ? Gaze.shut : shown.gaze
        if shown == .listening, !isShut { gaze.open += voice * 0.4 }
        let unit = width / Self.box.width
        return EyeLight(shape: EyeShape(gaze: gaze, look: glance, gap: 76, box: Self.box), mood: shown, unit: unit * 1.5, strength: 0.7)
            .frame(width: width, height: width * Self.box.height / Self.box.width)
            .animation(.easeOut(duration: 0.14), value: glance)
            .task(id: mood) { await live() }
            .accessibilityHidden(true)
    }

    private func live() async {
        glance = .zero
        withAnimation(.easeOut(duration: Beat.press)) { isShut = true }
        try? await Task.sleep(for: .seconds(0.12))
        guard !Task.isCancelled else { return }
        shown = mood
        withAnimation(Motion.calm ? nil : Beat.alive(Beat.big)) { isShut = false }
        guard !Motion.calm, mood != .asleep else { return }
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(mood == .working ? 1.3 : .random(in: 3...6)))
            guard !Task.isCancelled else { return }
            if mood == .working { glance = CGPoint(x: glance.x > 0 ? -1.6 : 1.6, y: 0) }
            withAnimation(.easeOut(duration: Beat.press)) { isShut = true }
            try? await Task.sleep(for: .seconds(0.10))
            withAnimation(.easeOut(duration: 0.16)) { isShut = false }
        }
    }
}

/// One symbol per activity. Each turns into the next instead of being swapped.
struct PhaseGlyph: View {
    let state: IslandState
    let levels: [CGFloat]

    private var phase: Phase { state.phase }

    var body: some View {
        ZStack {
            if phase == .listening || phase == .speaking {
                Waveform(levels: levels, color: phase.mood.core).transition(Motion.content)
            } else {
                symbol
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(tint)
                    .contentTransition(.symbolEffect(.replace))
                    .transition(Motion.content)
            }
        }
        .frame(width: 26, height: 22)
        .accessibilityHidden(true)
    }

    private var name: String {
        switch phase {
        case .starting: "power"
        case .network: "wifi.exclamationmark"
        case .thinking: "ellipsis"
        case .verifying: "checklist"
        case .acting: Tool.symbol(saying: state.live ? state.tools : state.detail)
        case .reading: "text.viewfinder"
        case .watching: "eye"
        case .done: "checkmark"
        case .muted, .problem: "mic.slash.fill"
        case .listening, .speaking: "waveform"
        }
    }

    private var tint: Color { phase == .muted ? .white.opacity(0.45) : phase.mood.core }

    @ViewBuilder private var symbol: some View {
        let image = Image(systemName: name)
        switch phase {
        case .starting, .thinking:
            image.symbolEffect(.variableColor.iterative.dimInactiveLayers, options: .repeat(.continuous), isActive: !Motion.calm)
        case .verifying, .reading, .watching, .network, .acting:
            image.symbolEffect(.breathe.pulse, options: .repeat(.continuous), isActive: !Motion.calm)
        default: image
        }
    }
}

extension Tool {
    /// The symbol for a step that is described in words, such as "Clicking Search" or "local · click".
    static func symbol(saying text: String) -> String {
        let words = text.replacingOccurrences(of: "local · ", with: "").lowercased().split(separator: " ")
        let rest = words.dropFirst().joined(separator: " ")
        return switch words.first ?? "" {
        case "opening" where rest.contains(".") || rest.contains("link") || rest.contains("browser"): "safari"
        case "opening" where rest.contains("file") || rest.contains("folder"), "listing": "folder"
        case "opening", "finding", "switching", "focusing", "minimizing", "maximizing", "restoring", "closing": "macwindow"
        case "clicking", "selecting", "moving": "cursorarrow.click"
        case "typing", "pressing", "holding": "keyboard"
        case "scrolling": "arrow.up.arrow.down"
        case "dragging", "drawing": "hand.draw"
        case "copying", "pasting": "doc.on.clipboard"
        case "reading" where rest.contains("clipboard"): "doc.on.clipboard"
        case "reading", "inspecting": "text.viewfinder"
        case "saving", "searching": "note.text"
        case "highlighting", "showing", "hiding", "clearing": "pencil.and.outline"
        case "waiting": "clock"
        case "watching": "eye"
        case "": "cursorarrow.rays"
        default: symbol(words.first.map(String.init))
        }
    }
}

struct Waveform: View {
    let levels: [CGFloat]
    let color: Color
    /// Speech is loudest in the middle of the picture, as in the system's own waveform.
    private static let shape: [CGFloat] = [0.55, 0.85, 1, 0.8, 0.5]

    var body: some View {
        HStack(spacing: 2.6) {
            ForEach(0..<IslandModel.bars, id: \.self) { bar in
                let level = bar < levels.count ? levels[bar] : 0
                Capsule().fill(color).frame(width: 3, height: 3 + 16 * level * Self.shape[bar])
            }
        }
    }
}

struct MicButton: View {
    let on: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            // Orange is how the system marks a microphone in use.
            Image(systemName: on ? "mic.fill" : "mic.slash.fill")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(on ? Mood.listening.core : .white.opacity(0.45))
                .contentTransition(.symbolEffect(.replace))
                .frame(width: 18, height: 22)
                .contentShape(.rect.inset(by: -4))
        }
        .buttonStyle(Springy())
        .accessibilityLabel(on ? "Turn off microphone" : "Turn on microphone")
    }
}

struct StopButton: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "stop.fill")
                .font(.system(size: 8.5, weight: .bold))
                .foregroundStyle(.red)
                .frame(width: 21, height: 21)
                .background(.red.opacity(0.24), in: .circle)
                .contentShape(.circle.inset(by: -5))
        }
        .buttonStyle(Springy())
        .accessibilityLabel("Stop")
    }
}

/// Gives under the finger, like the system's controls.
struct Springy: ButtonStyle {
    @State private var hovering = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .brightness(hovering ? 0.15 : 0)
            .scaleEffect(configuration.isPressed ? 0.86 : hovering ? 1.08 : 1)
            .animation(Motion.press, value: configuration.isPressed)
            .animation(Motion.press, value: hovering)
            .onHover { hovering = $0 }
    }
}

struct HideButton: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 9, weight: .bold))
                .foregroundStyle(.white.opacity(0.8))
                .frame(width: 21, height: 21)
                .background(.white.opacity(0.16), in: .circle)
                .contentShape(.circle.inset(by: -6))
        }
        .buttonStyle(Springy())
        .accessibilityLabel("Hide reply")
    }
}
