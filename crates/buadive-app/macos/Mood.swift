// What Titan is up to. His eyes say it: their color, and how far they are open.
import SwiftUI

/// How the eyes sit. All of it can move from one mood to the next.
struct Gaze: Equatable {
    /// 1 is the plain look, 0 is closed.
    var open: CGFloat
    /// How round the upper lid is.
    var arch: CGFloat = 0
    /// Points that the outer corners come down and the inner ones go up.
    var level: CGFloat = 0
    /// At 1 the lower lid pushes up into a smile.
    var smile: CGFloat = 0

    static let shut = Gaze(open: 0.05)
    static let startled = Gaze(open: 1.5, arch: 0.9)
}

enum Mood: Equatable {
    case ready, listening, working, done, stopped, asleep

    init(_ state: WindowState) {
        if let run = state.run, run.success == nil {
            self = .working
        } else if let ok = state.run?.success, !state.voice.listening {
            self = ok ? .done : .stopped
        } else if state.network != nil || state.starting != nil {
            self = .asleep
        } else if state.running {
            self = .working
        } else {
            self = state.voice.listening ? .listening : .ready
        }
    }

    /// For VoiceOver.
    var name: String {
        switch self {
        case .ready: "Ready"
        case .listening: "Listening"
        case .working: "Working"
        case .done: "Done"
        case .stopped: "Stopped"
        case .asleep: "Not ready yet"
        }
    }

    var glow: Color {
        switch self {
        case .ready, .listening: .hex(0x1A61FF)
        case .working: .hex(0xFF6A14)
        case .done: .hex(0x12C75A)
        case .stopped: .hex(0xFF2A22)
        case .asleep: .hex(0x5B6B80)
        }
    }

    /// The same light, close to its source.
    var core: Color { glow.mix(with: .white, by: 0.62) }

    var gaze: Gaze {
        switch self {
        case .ready: Gaze(open: 1)
        case .listening: Gaze(open: 1.22, arch: 0.55, level: 4)
        case .working: Gaze(open: 0.72)
        case .done: Gaze(open: 1, arch: 1.25, level: 21, smile: 1)
        case .stopped: Gaze(open: 0.72, arch: 0.15, level: 34)
        case .asleep: .shut
        }
    }
}

extension Color {
    static func hex(_ value: UInt32) -> Color {
        Color(
            red: Double(value >> 16 & 255) / 255, green: Double(value >> 8 & 255) / 255, blue: Double(value & 255) / 255)
    }

    /// The color of his eyes, for everything that can be pressed.
    static let titan = Color.hex(0x1A61FF)
}
