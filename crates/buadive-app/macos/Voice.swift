// Says the answers out loud. speech_out.rs decides what is said and when it stops.
import AVFoundation
import NaturalLanguage

@MainActor
final class Speaker: NSObject, AVSpeechSynthesizerDelegate {
    static let shared = Speaker()
    private let synthesizer = AVSpeechSynthesizer()
    private var current: AVSpeechUtterance?
    private var ended: (@convention(c) () -> Void)?

    override private init() {
        super.init()
        synthesizer.delegate = self
    }

    func say(_ text: String, _ ended: @escaping @convention(c) () -> Void) {
        quiet()
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice(for: text)
        utterance.pitchMultiplier = 0.92
        utterance.preUtteranceDelay = 0.05
        (current, self.ended) = (utterance, ended)
        synthesizer.speak(utterance)
    }

    func quiet() {
        current = nil
        synthesizer.stopSpeaking(at: .immediate)
    }

    /// British for English. An answer in another language gets a voice that can pronounce it.
    static func voice(for text: String) -> AVSpeechSynthesisVoice? {
        let recognizer = NLLanguageRecognizer()
        recognizer.processString(text)
        if let (language, sure) = recognizer.languageHypotheses(withMaximum: 1).first, language != .english, sure > 0.8,
           let voice = AVSpeechSynthesisVoice(language: language.rawValue) {
            return voice
        }
        // The better voices are downloads in System Settings. Daniel is on every Mac.
        let british = AVSpeechSynthesisVoice.speechVoices().filter { $0.language == "en-GB" }
        return british.max { rank($0) < rank($1) } ?? AVSpeechSynthesisVoice(language: "en-GB")
    }

    private static func rank(_ voice: AVSpeechSynthesisVoice) -> Int {
        voice.quality.rawValue * 2 + (voice.name.hasPrefix("Daniel") ? 1 : 0)
    }

    private func finish(_ id: ObjectIdentifier) {
        guard let current, ObjectIdentifier(current) == id else { return }
        self.current = nil
        ended?()
    }

    nonisolated func speechSynthesizer(_: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        let id = ObjectIdentifier(utterance)
        Task { @MainActor in Speaker.shared.finish(id) }
    }
}

@MainActor @_cdecl("bua_say")
func buaSay(_ text: UnsafePointer<CChar>, _ ended: @escaping @convention(c) () -> Void) {
    Speaker.shared.say(String(cString: text), ended)
}

@MainActor @_cdecl("bua_quiet")
func buaQuiet() { Speaker.shared.quiet() }
