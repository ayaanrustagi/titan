import AppKit
import SwiftUI

enum SettingsPage: String, CaseIterable, Identifiable {
    case general, model, voice, permissions, account, advanced
    var id: Self { self }

    var title: String {
        switch self {
        case .general: "General"
        case .model: "Model"
        case .voice: "Voice"
        case .permissions: "Permissions"
        case .account: "Account"
        case .advanced: "Advanced"
        }
    }

    var symbol: String {
        switch self {
        case .general: "gearshape"
        case .model: "cpu"
        case .voice: "waveform"
        case .permissions: "hand.raised"
        case .account: "person.crop.circle"
        case .advanced: "slider.horizontal.3"
        }
    }
}

@MainActor @Observable
final class WindowModel {
    private(set) var state = WindowState()
    /// How loud the microphone is, from 0 to 1.
    private(set) var level: Double = 0
    /// What just happened. It leaves by itself after a while.
    private(set) var message: String?
    @ObservationIgnored private var leaving: Task<Void, Never>?
    var draft = ""
    var confirmsClear = false
    @ObservationIgnored let director = Director()
    @ObservationIgnored var send: (Action) -> Void = { _ in }
    @ObservationIgnored var openSettings: (SettingsPage) -> Void = { _ in }

    func show(_ next: WindowState) {
        guard next != state else { return }
        // A task that gets a new line slides it in. Everything else changes at once.
        if let toast = next.toast, toast.id != state.toast?.id { say(toast.text) }
        let grows = next.run?.id == state.run?.id && next.run?.events.count != state.run?.events.count
        withAnimation(grows || next.running != state.running ? .smooth(duration: 0.3) : nil) { state = next }
        director.show(Mood(next))
    }

    private func say(_ text: String) {
        leaving?.cancel()
        withAnimation(.smooth(duration: 0.3)) { message = text }
        leaving = Task {
            try? await Task.sleep(for: .seconds(4))
            if !Task.isCancelled { withAnimation(.smooth(duration: 0.3)) { message = nil } }
        }
    }

    func hear(_ rms: Double) {
        let next = min(1, max(0, rms * 14))
        guard abs(next - level) > 0.01 || (next == 0 && level != 0) else { return }
        withAnimation(.smooth(duration: 0.16)) { level = next }
    }

    func isOn(_ name: Switch) -> Bool { state.switches[name.rawValue] ?? false }

    func toggle(_ name: Switch) -> Binding<Bool> {
        Binding(get: { self.isOn(name) }, set: { self.send(.toggle(name, $0)) })
    }

    func submit() {
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        send(.submit(text))
        draft = ""
    }

    func speak() {
        if state.voice.ready { send(.voice) } else { openSettings(.voice) }
    }
}

enum Format {
    static func seconds(_ ms: Double?) -> String? {
        guard let ms, ms > 0 else { return nil }
        if ms < 1000 { return "\(Int(ms)) ms" }
        let seconds = ms / 1000
        return seconds < 60 ? String(format: "%.1f s", seconds)
            : "\(Int(seconds) / 60) min \(Int(seconds) % 60) s"
    }

    /// "⌥⇧Space", as menus write it.
    static func keys(_ names: [String]) -> String {
        names.map { symbols[$0] ?? $0 }.joined()
    }

    static let symbols = ["Cmd": "⌘", "Command": "⌘", "Ctrl": "⌃", "Control": "⌃", "Alt": "⌥", "Option": "⌥", "Shift": "⇧"]
}
