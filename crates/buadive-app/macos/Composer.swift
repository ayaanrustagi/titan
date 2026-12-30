import SwiftUI

/// The message bar, with anything that needs saying right above it. Its parts are drops of glass
/// that flow into each other when they come and go.
struct Composer: View {
    @Bindable var model: WindowModel
    @FocusState private var focused: Bool
    @Namespace private var glass

    private var state: WindowState { model.state }
    private var empty: Bool { model.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        VStack(spacing: 10) {
            passing
            GlassEffectContainer(spacing: 6) {
                VStack(spacing: 10) {
                    notices
                    bar
                }
            }
        }
        .frame(maxWidth: Timeline.column)
        .padding(.horizontal, 24)
        .padding(.top, 8)
        .padding(.bottom, 20)
        .animation(Motion.resize, value: state.running)
        .animation(Motion.resize, value: noticeCount)
        .onAppear { focused = true }
        .onChange(of: state.run?.id) { if state.run == nil { focused = true } }
    }

    private var bar: some View {
        HStack(alignment: .bottom, spacing: 8) {
            TextField("Message", text: $model.draft, prompt: Text(prompt), axis: .vertical)
                .textFieldStyle(.plain)
                .font(.title3)
                .lineLimit(1...6)
                .focused($focused)
                .onSubmit(model.submit)
                .onChange(of: model.draft) { model.send(.draft(model.draft)) }
                .padding(.vertical, 11)
                .padding(.horizontal, 18)
                .frame(minHeight: 42)
                .contentShape(.rect)
                .onTapGesture { focused = true }
                .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 21, style: .continuous))
                .glassEffectID("field", in: glass)
            GlassDrop(
                title: state.voice.listening ? "Stop listening" : "Speak",
                symbol: state.voice.listening ? "mic.fill" : "mic",
                tint: state.voice.listening ? .titan : nil
            ) { spot in
                model.director.press(at: spot)
                model.speak()
            }
                .scaleEffect(1 + (state.voice.listening ? model.level * 0.12 : 0))
                .glassEffectID("microphone", in: glass)
            if state.running {
                GlassDrop(title: "Stop", symbol: "stop.fill", tint: .red) { _ in model.send(.stop) }
                    .glassEffectID("stop", in: glass)
            }
            if !state.running || !empty {
                GlassDrop(title: "Send", symbol: "arrow.up", tint: .titan) { spot in
                    model.director.press(at: spot)
                    model.submit()
                }
                    .disabled(empty)
                    .glassEffectID("send", in: glass)
            }
        }
    }

    /// What is being heard appears where it would be typed.
    private var prompt: String {
        guard state.voice.listening else { return "What would you like to do?" }
        return state.hearing.isEmpty ? "Listening…" : state.hearing
    }

    /// What just happened.
    @ViewBuilder private var passing: some View {
        if let text = model.message {
            Text(text)
                .font(.callout)
                .foregroundStyle(.secondary)
                .lineLimit(2)
                .contentTransition(.opacity)
                .frame(maxWidth: .infinity)
                .transition(.opacity)
        }
    }

    private var asksForVoice: Bool { state.setup == nil && (!state.voice.installed || state.voice.installing != nil) }

    private var noticeCount: Int {
        [state.starting != nil, state.network != nil, state.lens != nil, asksForVoice].count { $0 }
    }

    @ViewBuilder private var notices: some View {
        if let starting = state.starting {
            NoticeRow(symbol: "hourglass", title: starting, text: "The first start takes a few seconds.")
                .glassEffectID("starting", in: glass)
        }
        if let network = state.network {
            NoticeRow(symbol: "wifi.exclamationmark", title: network.title, text: network.text)
                .glassEffectID("network", in: glass)
        }
        if let lens = state.lens {
            NoticeRow(symbol: "viewfinder", title: lens) {
                Button("Clear") { model.send(.clearLens) }
            }
            .glassEffectID("lens", in: glass)
        }
        if asksForVoice {
            VoiceNotice(voice: state.voice, install: { model.send(.installVoice) })
                .glassEffectID("voice", in: glass)
        }
    }
}

struct NoticeRow<Trailing: View>: View {
    let symbol: String
    let title: String
    let text: String?
    let trailing: Trailing

    init(symbol: String, title: String, text: String? = nil, @ViewBuilder trailing: () -> Trailing = { EmptyView() }) {
        (self.symbol, self.title, self.text) = (symbol, title, text)
        self.trailing = trailing()
    }

    var body: some View {
        HStack(spacing: 11) {
            Image(systemName: symbol).font(.title3).foregroundStyle(.secondary).frame(width: 24)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).fontWeight(.medium)
                if let text { Text(text).font(.callout).foregroundStyle(.secondary) }
            }
            Spacer(minLength: 8)
            trailing
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 11)
        .glassSheet(20)
    }
}

struct VoiceNotice: View {
    let voice: VoiceStatus
    let install: () -> Void

    var body: some View {
        if let percent = voice.installing {
            NoticeRow(symbol: "waveform", title: "Installing \(voice.chosen.name)", text: "\(percent)%") {
                ProgressView(value: Double(percent), total: 100).frame(width: 160)
            }
        } else {
            NoticeRow(symbol: "waveform", title: "Set up voice", text: voice.installError ?? voice.offer) {
                Button(voice.installError == nil ? "Install" : "Try Again", action: install).buttonStyle(.borderedProminent)
                    .buttonBorderShape(.capsule)
            }
        }
    }
}
