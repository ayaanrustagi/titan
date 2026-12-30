import SwiftUI

/// The first-run pages.
struct WelcomeView: View {
    let model: WindowModel

    /// The page that looks for Claude Code. Nothing works without it.
    static let claude = 1
    static let last = 4
    /// Stays on the last page that was shown while the sheet slides away.
    @State private var page = 0

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                if page > 0 {
                    Button("Back", systemImage: "chevron.left") { model.send(.setup(page - 1)) }.labelStyle(.iconOnly)
                }
                Spacer()
                if page < Self.last {
                    Button("Skip") { model.send(page < Self.claude && !model.state.claude.ready ? .setup(Self.claude) : .finishSetup) }
                }
            }
            .buttonStyle(.glass)
            .controlSize(.large)
            .frame(height: 34)
            Group {
                switch page {
                case 0: Hello()
                case Self.claude: ClaudePage(model: model)
                case 2: VoicePage(model: model)
                case 3: AccessPage(model: model)
                default: ReadyPage(model: model)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .transition(Motion.content)
            .id(page)
            footer
        }
        .padding(22)
        .frame(width: 600, height: 620)
        .background { Ground() }
        .tint(.titan)
        .onChange(of: model.state.setup, initial: true) { old, new in
            guard let new else { return }
            withAnimation(old == new ? nil : Motion.resize) { page = new }
        }
    }

    private var footer: some View {
        VStack(spacing: 14) {
            HStack(spacing: 10) {
                if page == Self.last {
                    Button { finish(settings: true) } label: { Text("Choose Model…").frame(minWidth: 130) }
                        .buttonStyle(.glass)
                }
                if page == Self.claude, !model.state.claude.ready {
                    Button(action: advance) { Text("Later").frame(minWidth: 170) }.buttonStyle(.glass)
                } else {
                    Button(action: advance) { Text(next).frame(minWidth: 170) }
                        .buttonStyle(.glassProminent)
                        .keyboardShortcut(.defaultAction)
                }
            }
            .controlSize(.extraLarge)
            HStack(spacing: 7) {
                ForEach(0...Self.last, id: \.self) { index in
                    Circle().fill(.primary.opacity(index == page ? 0.8 : 0.2)).frame(width: 6, height: 6)
                }
            }
            .accessibilityHidden(true)
        }
    }

    private var next: String {
        switch page {
        case 2: model.state.voice.ready ? "Continue" : "Continue Without Voice"
        case Self.last: "Open Titan"
        default: "Continue"
        }
    }

    private func advance() {
        page < Self.last ? model.send(.setup(page + 1)) : finish(settings: false)
    }

    private func finish(settings: Bool) {
        model.send(.finishSetup)
        if settings { model.openSettings(.model) }
    }
}

/// The first thing anyone sees of him.
private struct Hello: View {
    @State private var director = Director()

    var body: some View {
        VStack(spacing: 26) {
            TitanFace(height: 330, director: director)
            VStack(spacing: 6) {
                Text("I’m Titan.").font(.system(size: 34, weight: .bold))
                Text("Say it or type it. I do it on your Mac.").font(.title3).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contentShape(.rect)
        .onContinuousHover { phase in
            guard !Motion.calm, case .active(let spot) = phase else { return }
            director.look = CGPoint(x: max(-1, min(1, spot.x / 278 - 1)), y: max(-1, min(1, spot.y / 220 - 0.9)))
        }
    }
}

private struct PageTitle: View {
    let symbol: String
    let title: String
    let text: String

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: symbol).font(.system(size: 42)).foregroundStyle(.tint).symbolRenderingMode(.hierarchical)
            Text(title).font(.largeTitle.bold())
            Text(text).foregroundStyle(.secondary).frame(maxWidth: 430)
        }
        .multilineTextAlignment(.center)
    }
}

/// Rows in one box that is as tall as they are.
private struct Boxed: ViewModifier {
    func body(content: Content) -> some View {
        content
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .scrollDisabled(true)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// Looks for Claude Code and its sign-in, and helps with the one that is missing.
private struct ClaudePage: View {
    let model: WindowModel

    private static let guide = URL(string: "https://code.claude.com/docs/en/setup")!
    /// He sleeps until Claude is there.
    @State private var director = Director()
    private var claude: ClaudeStatus { model.state.claude }
    private var mood: Mood { claude.ready ? .done : claude.connecting ? .working : .asleep }
    /// Before the first look nothing is known, so nothing is asked for.
    private var looking: Bool { claude.connect == nil && !claude.ready }
    private var offersGuide: Bool { !claude.installed && !claude.connecting && !looking }

    var body: some View {
        VStack(spacing: 14) {
            TitanFace(height: 168, director: director).padding(.bottom, 4)
            VStack(spacing: 6) {
                Text(claude.ready ? "Claude Is Ready" : "Titan Needs Claude").font(.largeTitle.bold())
                Text("Claude does the thinking, on your own plan.").foregroundStyle(.secondary)
            }
            Form {
                CheckRow(symbol: "terminal", name: "Claude Code", done: claude.installed, waits: looking) {
                    claude.installed ? "Installed" : looking ? "Looking for it…" : claude.help
                } action: { connect }
                CheckRow(symbol: "person.crop.circle", name: "Claude account", done: claude.ready, waits: looking) {
                    claude.ready ? claude.email ?? "Signed in" : claude.installed ? claude.help : "You need a paid plan, like Pro or Max."
                } action: {
                    if claude.installed { connect }
                }
            }
            .modifier(Boxed())
            Link("Install it yourself", destination: Self.guide)
                .font(.callout)
                .opacity(offersGuide ? 1 : 0)
                .disabled(!offersGuide)
                .accessibilityHidden(!offersGuide)
        }
        .onChange(of: mood, initial: true) { director.show(mood) }
        .animation(Motion.calm ? nil : .smooth(duration: 0.3), value: claude)
        // Someone may install it or sign in outside of Titan too.
        .task(id: claude.ready) {
            while !claude.ready, !Task.isCancelled {
                model.send(.lookForClaude)
                try? await Task.sleep(for: .seconds(3))
            }
        }
    }

    @ViewBuilder private var connect: some View {
        if claude.connecting {
            ProgressView().controlSize(.small).accessibilityLabel(claude.connect ?? "")
        } else if let connect = claude.connect {
            Button(connect) { model.send(.signIn) }.buttonStyle(.glassProminent).disabled(claude.busy)
        }
    }
}

/// One thing that has to be there, with a tick once it is.
private struct CheckRow<Action: View>: View {
    let symbol: String
    let name: String
    let done: Bool
    let waits: Bool
    let about: () -> String
    @ViewBuilder let action: () -> Action

    var body: some View {
        LabeledContent {
            if done {
                Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.multicolor).imageScale(.large)
                    .accessibilityLabel("Done")
            } else if waits {
                ProgressView().controlSize(.small)
            } else {
                action()
            }
        } label: {
            Label {
                Text(name)
                Text(about())
            } icon: {
                Image(systemName: symbol).symbolRenderingMode(.hierarchical).foregroundStyle(.tint)
            }
        }
    }
}

private struct VoicePage: View {
    let model: WindowModel

    var body: some View {
        VStack(spacing: 14) {
            PageTitle(
                symbol: "waveform", title: "Talk to Your Mac",
                text: "Speech becomes text on this Mac. The text, and what is on the screen, goes to Claude to plan each step.")
            Form {
                SpeechPicker(model: model)
                VoiceInstall(model: model)
            }
            .modifier(Boxed())
        }
    }
}

private struct AccessPage: View {
    let model: WindowModel

    var body: some View {
        VStack(spacing: 14) {
            PageTitle(
                symbol: "hand.raised", title: "Let It See and Click",
                text: "macOS asks for each of these. You can change them at any time in System Settings.")
            Form {
                ForEach(model.state.permissions) { PermissionRow(permission: $0) { model.send(.permission($0)) } }
            }
            .modifier(Boxed())
        }
    }
}

private struct ReadyPage: View {
    let model: WindowModel

    private var claude: ClaudeStatus { model.state.claude }

    var body: some View {
        VStack(spacing: 14) {
            PageTitle(
                symbol: "checkmark.circle", title: "You’re in Control",
                text: "\(Format.keys(model.state.shortcut.keys)) turns the microphone on and off. \(stop) ends the task. Try saying “Open YouTube”.")
            Form {
                if !claude.ready {
                    LabeledContent {
                        Button("Set Up…") { model.send(.setup(WelcomeView.claude)) }
                    } label: {
                        Text(claude.status)
                        Text("Titan can’t do anything without it.")
                    }
                }
                LabeledContent("Model", value: model.state.model.name)
            }
            .modifier(Boxed())
        }
    }

    private var stop: String { model.isOn(.hideNotch) ? "Esc" : "Stop on the notch" }
}
