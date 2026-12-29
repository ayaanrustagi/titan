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
        .onHover { inside in
            withAnimation(Motion.press) { model.hovering = inside }
            model.send(inside ? .enter : .leave)
        }
        // At rest it swells a little under the pointer, to show that it can be clicked.
        .scaleEffect(m.stage == .idle && model.hovering ? 1.06 : 1, anchor: .top)
        .padding(.top, model.place.floating ? model.place.inset : 0)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Titan")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { model.send(.press) }
        .accessibilityValue(model.state.detail.isEmpty ? model.state.title : "\(model.state.title), \(model.state.detail)")
    }

    private func content(_ m: Metrics) -> some View {
        VStack(spacing: 0) {
            Bar(model: model, metrics: m)
            switch m.stage {
            case .idle, .wings: EmptyView()
            case .line: StatusLine(state: model.state).frame(height: Metrics.lineRow - 6).transition(Motion.content)
            case .reply: ReplyCard(model: model).transition(Motion.content)
            case .detail: DetailRows(state: model.state).transition(Motion.content)
            }
        }
    }
}

/// Black where it meets the camera, and clear glass further down. A floating one is glass all over.
private struct IslandBody: View {
    let shape: IslandShape
    let metrics: Metrics
    let floating: Bool

    private var glassy: Bool { floating || metrics.stage > .wings }

    var body: some View {
        ZStack {
            if glassy {
                Color.clear.glassEffect(.regular.tint(.black.opacity(0.3)), in: shape).transition(.opacity)
            }
            shape.fill(LinearGradient(
                stops: [
                    .init(color: .black.opacity(floating ? 0.3 : 1), location: 0),
                    .init(color: .black.opacity(floating ? 0.3 : 1), location: metrics.bar / max(metrics.height, 1)),
                    .init(color: .black.opacity(floating ? 0.3 : glassy ? 0.42 : 1), location: 1),
                ],
                startPoint: .top, endPoint: .bottom))
        }
    }
}

/// Beside the camera: who is speaking on the left, what is happening on the right.
private struct Bar: View {
    let model: IslandModel
    let metrics: Metrics

    var body: some View {
        let s = model.state
        let inline = model.place.floating || model.place.housing.width == 0
        let open = metrics.stage != .idle
        HStack(spacing: 0) {
            HStack(spacing: 9) {
                Logo(size: open ? 19 : 17)
                // When the microphone is the news, the right side already shows it.
                if open && s.phase != .muted && s.phase != .problem {
                    MicButton(on: s.listening) { model.send(.toggleMic) }.transition(Motion.content)
                }
            }
            .geometryGroup()
            .padding(.leading, side(open ? 13 : 10))
            Group {
                if inline && open && metrics.stage == .wings {
                    StatusLine(state: s, leading: true).padding(.horizontal, 10).transition(Motion.content)
                } else {
                    Spacer(minLength: 0)
                }
            }
            .frame(maxWidth: .infinity)
            HStack(spacing: 9) {
                PhaseGlyph(phase: s.phase, open: open, levels: model.levels)
                if open && (s.running || s.listening) {
                    StopButton { model.send(.stop) }.transition(Motion.content)
                }
            }
            .geometryGroup()
            .padding(.trailing, side(open ? (s.running || s.listening ? 7 : 13) : 10))
        }
        .frame(width: metrics.width, height: metrics.bar)
        .geometryGroup()
    }

    /// A floating notch is round at the top too, so an open one keeps clear of the corners.
    private func side(_ edge: CGFloat) -> CGFloat {
        model.place.floating && metrics.stage >= .reply ? edge + 6 : edge
    }
}

/// "Thinking", and what about. Speech keeps its newest words in view.
private struct StatusLine: View {
    let state: IslandState
    var leading = false

    var body: some View {
        HStack(spacing: 6) {
            Text(state.title)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.white)
                .contentTransition(.interpolate)
                .fixedSize()
                .id(state.title)
                .transition(Motion.content)
            if !state.detail.isEmpty {
                Text(state.detail)
                    .font(.system(size: 13))
                    .foregroundStyle(.white.opacity(state.live ? 0.8 : 0.58))
                    .truncationMode(state.live ? .head : .tail)
                    .contentTransition(.opacity)
                    .transition(Motion.content)
            }
        }
        .lineLimit(1)
        .padding(.horizontal, leading ? 0 : 20)
        .frame(maxWidth: .infinity, alignment: leading ? .leading : .center)
    }
}

private struct ReplyCard: View {
    let model: IslandModel

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Text(model.state.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(.white)
                Text(model.state.clock)
                    .font(.system(size: 12)).monospacedDigit()
                    .foregroundStyle(.white.opacity(0.45))
                    .contentTransition(.numericText())
                Spacer()
                Button { model.send(.hideReply) } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 8.5, weight: .bold))
                        .foregroundStyle(.white.opacity(0.7))
                        .frame(width: 18, height: 18)
                        .background(.white.opacity(0.14), in: .circle)
                        .contentShape(.circle.inset(by: -6))
                }
                .buttonStyle(Springy())
                .accessibilityLabel("Hide reply")
            }
            .frame(height: 20)
            Text(model.state.reply.trimmingCharacters(in: .whitespacesAndNewlines))
                .font(Font(Metrics.replyFont))
                .foregroundStyle(.white.opacity(0.9))
                .lineLimit(Metrics.replyLines)
                .frame(maxWidth: .infinity, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
                .contentTransition(.opacity)
        }
        .padding(.horizontal, 18)
    }
}

private struct DetailRows: View {
    let state: IslandState

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Text(state.goal.isEmpty ? state.title : state.goal)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.white)
                    .truncationMode(state.live ? .head : .tail)
                    .contentTransition(.opacity)
                Spacer(minLength: 8)
                if !state.goal.isEmpty {
                    Text(state.title)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white.opacity(0.55))
                        .fixedSize()
                        .id(state.title)
                        .transition(Motion.content)
                }
            }
            .frame(height: Metrics.detailRow)
            ZStack {
                if state.flash.isEmpty {
                    VStack(spacing: 0) {
                        row("Plan", state.plan)
                        row("Tools", state.tools)
                        if state.reply.isEmpty { row("Reply", "") }
                    }
                    .transition(Motion.content)
                } else {
                    Text(state.flash)
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .id(state.flash)
                        .transition(Motion.content)
                }
            }
            .frame(height: Metrics.detailRow * (state.reply.isEmpty ? 3 : 2))
            if !state.reply.isEmpty { row("Reply", state.reply, clock: state.clock) }
        }
        .lineLimit(1)
        .padding(.horizontal, 20)
        .padding(.top, 8)
    }

    private func row(_ name: String, _ text: String, clock: String = "") -> some View {
        HStack(spacing: 0) {
            Text(name)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(.white.opacity(0.42))
                .frame(width: 46, alignment: .leading)
            Text(text.isEmpty ? "–" : text.replacingOccurrences(of: "\n", with: " "))
                .font(.system(size: 13))
                .foregroundStyle(.white.opacity(text.isEmpty ? 0.25 : 0.86))
                .contentTransition(.opacity)
            Spacer(minLength: 10)
            if !clock.isEmpty {
                Text(clock)
                    .font(.system(size: 12)).monospacedDigit()
                    .foregroundStyle(.white.opacity(0.42))
                    .contentTransition(.numericText())
                    .fixedSize()
            }
        }
        .frame(height: Metrics.detailRow)
    }
}
