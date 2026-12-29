import SwiftUI

struct VoicePane: View {
    let model: WindowModel

    private var voice: VoiceStatus { model.state.voice }

    var body: some View {
        Section("Speech") {
            SpeechPicker(model: model)
            VoiceInstall(model: model)
            if voice.choosesVietnamese {
                Setting("Vietnamese", "Turn this off to detect the language by itself.", model.toggle(.vietnamese))
            }
            Setting("Fix names from the screen", "Corrects app and channel names. Dictated text stays as you said it.",
                    model.toggle(.contextCorrection))
        }
        Section("Microphone") {
            LabeledContent("Input") {
                Picker("Input", selection: Binding(get: { voice.input }, set: { model.send(.microphone($0)) })) {
                    Text("System Default").tag(String?.none)
                    ForEach(inputs, id: \.self) { Text($0).tag(Optional($0)) }
                }
                .labelsHidden()
                Button("Look for Microphones", systemImage: "arrow.clockwise") { model.send(.refreshMicrophones) }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.borderless)
                    .help("Look for microphones again")
            }
            LabeledContent {
                LevelBar(level: voice.listening ? model.level : 0)
            } label: {
                Text(voice.listening ? "Listening" : "Muted")
                if voice.ready, let error = voice.error {
                    Label { Text(error) } icon: {
                        Image(systemName: "exclamationmark.triangle.fill").symbolRenderingMode(.multicolor)
                    }
                } else {
                    Text(voice.microphone.isEmpty ? "Waiting for the microphone" : voice.microphone)
                }
            }
            LabeledContent {
                Button("Voice Isolation…") { model.send(.microphoneModes) }
            } label: {
                Text("Background sound")
                Text("Sound from this Mac is left out. For other people and noise, start listening and choose Voice Isolation.")
            }
        }
        Section {
            Setting("Say answers out loud", "Start talking, press Esc or choose Stop to interrupt.", model.toggle(.speakAnswers))
            Setting("Listen when the app opens", "The shortcut turns listening on and off.", model.toggle(.listenOnStartup))
            Picker(selection: Binding(get: { voice.idleSeconds }, set: { model.send(.idleUnload($0)) })) {
                Text("Never").tag(0)
                Text("After 1 minute").tag(60)
                Text("After 5 minutes").tag(300)
                Text("After 15 minutes").tag(900)
                Text("After 30 minutes").tag(1800)
            } label: {
                Text("Free memory when idle")
                Text("Speech loads again by itself when you press the shortcut.")
            }
        }
        .onAppear { model.send(.refreshMicrophones) }
    }

    /// One that is saved but not plugged in still shows, so the choice is not blank.
    private var inputs: [String] {
        guard let saved = voice.input, !voice.inputs.contains(saved) else { return voice.inputs }
        return voice.inputs + [saved]
    }
}

struct SpeechPicker: View {
    let model: WindowModel

    private var voice: VoiceStatus { model.state.voice }

    var body: some View {
        Picker(selection: Binding(get: { voice.model ?? 0 }, set: { model.send(.speechModel($0)) })) {
            ForEach(voice.models.indices, id: \.self) { index in
                Text("\(voice.models[index].name) (\(voice.models[index].languages))").tag(index)
            }
        } label: {
            Text("Speech model")
            Text("Runs on this Mac. What you say is never sent as sound.")
        }
        .disabled(voice.installing != nil)
    }
}

/// Where the speech model stands, and the button that gets it.
struct VoiceInstall: View {
    let model: WindowModel

    private var voice: VoiceStatus { model.state.voice }

    var body: some View {
        if let percent = voice.installing {
            LabeledContent("Installing \(voice.chosen.name)") {
                ProgressView(value: Double(percent), total: 100).frame(width: 150)
                Text("\(percent)%").monospacedDigit().foregroundStyle(.secondary)
            }
        } else if voice.ready, voice.installed {
            LabeledContent {
                Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.multicolor).accessibilityLabel("Ready")
            } label: {
                Text("\(voice.chosen.name) is ready")
            }
            if let size = voice.moreLanguages {
                LabeledContent {
                    Button("Install") {
                        model.send(.speechModel(0))
                        model.send(.installVoice)
                    }
                } label: {
                    Text("Add 14 languages")
                    Text("Cohere Transcribe 2 Nano, \(size) MB. Moonshine Medium understands English only.")
                }
            }
        } else if voice.checking {
            LabeledContent("Checking speech files…") { ProgressView().controlSize(.small) }
        } else if voice.installed {
            LabeledContent {
                Button("Repair") { model.send(.installVoice) }.buttonStyle(.glassProminent)
            } label: {
                Text("\(voice.chosen.name) could not start")
                Text(voice.installError ?? voice.error ?? "Repair downloads it again.")
            }
        } else {
            LabeledContent {
                Button(voice.installError == nil ? "Install" : "Try Again") { model.send(.installVoice) }
                    .buttonStyle(.glassProminent)
            } label: {
                Text("\(voice.chosen.name) is not installed")
                Text(voice.installError ?? "\(voice.size) MB, with the speech libraries it needs.")
            }
        }
    }
}

struct LevelBar: View {
    let level: Double

    var body: some View {
        Capsule().fill(.quaternary)
            .overlay(alignment: .leading) {
                GeometryReader { space in
                    Capsule().fill(.green).frame(width: max(0, space.size.width * level))
                }
            }
            .frame(width: 150, height: 6)
            .accessibilityHidden(true)
    }
}
