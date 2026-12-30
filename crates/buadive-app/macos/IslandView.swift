import SwiftUI

struct IslandView: View {
    let model: IslandModel

    var body: some View {
        let m = model.metrics
        let shape = IslandShape(corner: m.corner, top: model.place.floating ? m.corner : 0, flare: m.flare)
        ZStack(alignment: .top) {
            IslandBody(shape: shape, metrics: m, floating: model.place.floating)
            content(m)
                .frame(width: m.width, height: m.height, alignment: .top)
                // Words and icons ride along with the notch instead of waiting at their final place.
                .geometryGroup()
                .clipShape(IslandShape(corner: m.corner, top: model.place.floating ? m.corner : 0, flare: 0))
        }
        .frame(width: m.width + m.flare * 2, height: m.height)
        .contentShape(shape)
        .onTapGesture { model.send(.press) }
        .onHover { model.point($0) }
        // At rest it swells a little under the pointer, to show that it can be clicked.
        .scaleEffect(m.seat.isAway ? 0.5 : m.stage == .idle && model.hovering ? 1.06 : 1, anchor: m.seat.isBeside ? .center : .top)
        .opacity(m.seat.isAway ? 0 : 1)
        .allowsHitTesting(!m.seat.isAway)
        .offset(x: m.seat.point.x, y: m.seat.point.y)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Titan")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { model.send(.press) }
        .accessibilityAction(named: "Stop") { model.send(.stop) }
        .accessibilityAction(named: "Switch microphone") { model.send(.toggleMic) }
        .accessibilityValue(model.state.detail.isEmpty ? model.state.title : "\(model.state.title), \(model.state.detail)")
    }

    private func content(_ m: Metrics) -> some View {
        VStack(spacing: 0) {
            Bar(model: model, metrics: m)
            switch m.stage {
            case .idle, .wings: EmptyView()
            case .line: Trouble(text: model.state.title).transition(Motion.content)
            case .reply: Reply(text: model.state.reply).transition(Motion.content)
            case .detail: Trail(state: model.state, levels: model.levels).transition(Motion.content)
            }
        }
    }
}

/// Black where it meets the camera, and clear glass further down. A floating one is glass all over,
/// except in the menu bar, where the island beside it is black too.
private struct IslandBody: View {
    let shape: IslandShape
    let metrics: Metrics
    let floating: Bool

    private var isClear: Bool { floating && !metrics.seat.isBeside }
    private var glassy: Bool { isClear || metrics.stage > .wings }

    var body: some View {
        ZStack {
            if glassy {
                Color.clear.glassEffect(.regular.tint(.black.opacity(0.3)), in: shape).transition(.opacity)
            }
            shape.fill(LinearGradient(
                stops: [
                    .init(color: .black.opacity(isClear ? 0.3 : 1), location: 0),
                    .init(color: .black.opacity(isClear ? 0.3 : 1), location: metrics.bar / max(metrics.height, 1)),
                    .init(color: .black.opacity(isClear ? 0.3 : glassy ? 0.42 : 1), location: 1),
                ],
                startPoint: .top, endPoint: .bottom))
        }
    }
}

/// Beside the camera: Titan on the left, what he is doing on the right. The pointer brings out the buttons.
private struct Bar: View {
    let model: IslandModel
    let metrics: Metrics

    private var isInline: Bool { model.place.floating || model.place.housing.width == 0 }

    var body: some View {
        let s = model.state, isOpen = metrics.stage != .idle, hears = s.phase.mood == .listening
        HStack(spacing: 0) {
            HStack(spacing: 9) {
                if metrics.stage != .detail {
                    Gazing(mood: isOpen ? s.phase.mood : .asleep, width: isOpen ? 30 : 24, voice: hears ? model.levels.max() ?? 0 : 0)
                    .transition(Motion.content)
                }
                if isOpen, model.hovering, s.phase != .problem {
                    MicButton(on: s.listening) { model.send(.toggleMic) }.transition(Motion.content)
                }
            }
            .geometryGroup()
            if isInline && !isOpen {
                EmptyView()
            } else {
                Spacer(minLength: 0)
                right(s, isOpen: isOpen).geometryGroup()
            }
        }
        .padding(.horizontal, isInline && !isOpen ? 0 : isOpen ? 13 : 10)
        .padding(.horizontal, model.place.floating && metrics.stage >= .reply ? 6 : 0)
        .frame(width: metrics.width, height: metrics.bar)
        .geometryGroup()
    }

    @ViewBuilder private func right(_ s: IslandState, isOpen: Bool) -> some View {
        ZStack {
            if !isOpen {
                Color.clear
            } else if model.hovering, s.running || s.listening {
                StopButton { model.send(.stop) }.transition(Motion.content)
            } else if model.hovering, metrics.stage == .reply {
                HideButton { model.send(.hideReply) }.transition(Motion.content)
            } else if metrics.stage != .detail {
                PhaseGlyph(state: s, levels: model.levels).transition(Motion.content)
            }
        }
        .frame(width: 26, height: 24)
    }
}

/// The only status in words: something that he cannot solve himself.
private struct Trouble: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.system(size: 13, weight: .semibold))
            .foregroundStyle(.white)
            .lineLimit(1)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity)
            .frame(height: Metrics.lineRow - 6)
    }
}

/// An answer, and nothing around it.
private struct Reply: View {
    let text: String

    var body: some View {
        Text(text.trimmingCharacters(in: .whitespacesAndNewlines))
            .font(Font(Metrics.replyFont))
            .foregroundStyle(.white)
            .lineLimit(Metrics.replyLines)
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            .contentTransition(.opacity)
            .padding(.horizontal, Metrics.edge)
            .padding(.top, 4)
    }
}

/// The larger view: Titan, what was asked, and one symbol for every step so far.
private struct Trail: View {
    let state: IslandState
    let levels: [CGFloat]
    private static let shown = 8

    var body: some View {
        let steps = Array(state.history.enumerated().suffix(Self.shown))
        HStack(spacing: 16) {
            Gazing(mood: state.phase.mood, width: 62, voice: state.phase.mood == .listening ? levels.max() ?? 0 : 0)
            VStack(alignment: .leading, spacing: 9) {
                let text = state.live ? state.detail : state.goal
                if !text.isEmpty {
                    Text(text)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .truncationMode(state.live ? .head : .tail)
                        .contentTransition(.opacity)
                }
                HStack(spacing: 7) {
                    ForEach(steps, id: \.offset) { _, step in
                        Image(systemName: Tool.symbol(saying: step))
                            .font(.system(size: 11.5, weight: .semibold))
                            .foregroundStyle(.white.opacity(0.62))
                            .frame(width: 25, height: 25)
                            .background(.white.opacity(0.10), in: .circle)
                            .transition(.scale(scale: 0.3).combined(with: .opacity))
                    }
                    if state.running {
                        PhaseGlyph(state: state, levels: levels)
                            .scaleEffect(0.82)
                            .frame(width: 25, height: 25)
                            .background(state.phase.mood.glow.opacity(0.32), in: .circle)
                    }
                }
                .animation(Motion.grow, value: state.history)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Metrics.edge)
        .padding(.top, 2)
        .frame(height: 68)
    }
}
