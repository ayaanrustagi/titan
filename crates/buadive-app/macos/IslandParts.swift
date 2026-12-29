import SwiftUI

struct Logo: View {
    static var image: CGImage?
    let size: CGFloat

    var body: some View {
        Group {
            if let image = Self.image {
                // The picture has a wide dark margin, which would leave the arrow too small here.
                Image(decorative: image, scale: 1).resizable().interpolation(.high).scaleEffect(1.32)
            } else {
                Image(systemName: "cursorarrow").resizable().scaledToFit()
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// One symbol per activity. Each turns into the next instead of being swapped.
struct PhaseGlyph: View {
    let phase: Phase
    let open: Bool
    let levels: [CGFloat]

    private var hears: Bool { !open || phase == .listening || phase == .speaking }

    var body: some View {
        ZStack {
            if hears {
                Waveform(levels: open ? levels : [], lit: open).transition(Motion.content)
            } else {
                symbol
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(tint)
                    .contentTransition(.symbolEffect(.replace))
                    .transition(Motion.content)
            }
        }
        .frame(width: 24, height: 20)
        .accessibilityHidden(true)
    }

    private var name: String {
        switch phase {
        case .starting: "progress.indicator"
        case .network: "wifi.exclamationmark"
        case .thinking: "ellipsis"
        case .verifying: "checkmark.circle"
        case .acting: "cursorarrow.rays"
        case .reading: "text.viewfinder"
        case .watching: "eye"
        case .done: "checkmark.circle.fill"
        case .muted, .problem: "mic.slash.fill"
        case .listening, .speaking: "waveform"
        }
    }

    private var tint: Color {
        switch phase {
        case .done: .green
        case .network, .problem: .orange
        case .muted: .white.opacity(0.5)
        default: .white
        }
    }

    @ViewBuilder private var symbol: some View {
        let image = Image(systemName: name)
        switch phase {
        case .starting, .thinking, .acting:
            image.symbolEffect(.variableColor.iterative.dimInactiveLayers, options: .repeat(.continuous), isActive: !Motion.calm)
        case .verifying, .reading, .watching, .network:
            image.symbolEffect(.breathe.pulse, options: .repeat(.continuous), isActive: !Motion.calm)
        default: image
        }
    }
}

struct Waveform: View {
    let levels: [CGFloat]
    let lit: Bool
    /// Speech is loudest in the middle of the picture, as in the system's own waveform.
    private static let shape: [CGFloat] = [0.55, 0.85, 1, 0.8, 0.5]

    var body: some View {
        HStack(spacing: 2.4) {
            ForEach(0..<IslandModel.bars, id: \.self) { bar in
                let level = bar < levels.count ? levels[bar] : 0
                Capsule()
                    .fill(.white.opacity(lit ? 0.55 + 0.45 * level : 0.4))
                    .frame(width: 2.6, height: 2.6 + 14 * level * Self.shape[bar])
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
                .foregroundStyle(on ? .orange : .white.opacity(0.45))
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
