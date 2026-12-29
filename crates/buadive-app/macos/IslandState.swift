// What the notch shows, and how big it is while showing it. No drawing here.
import AppKit

enum Phase: String, Codable {
    case starting, network, speaking, listening, thinking, verifying
    case acting, reading, watching, done, muted, problem
}

/// Sent by the Rust side whenever something changes. Field names match `Scene` in notch/macos.rs.
struct IslandState: Codable, Equatable {
    var open = false
    var compact = true
    /// The microphone was just switched, so say so in words for a moment.
    var announce = false
    var phase = Phase.muted
    var title = ""
    var detail = ""
    /// `detail` is what the user is saying right now, so its end matters more than its start.
    var live = false
    var goal = ""
    var plan = ""
    var tools = ""
    var reply = ""
    var clock = ""
    var flash = ""
    var showReply = false
    var running = false
    var listening = false
}

/// The screen the notch is on.
struct Place: Equatable {
    /// The camera housing. Zero on a display without one.
    var housing = CGSize.zero
    var floating = false
    /// Distance from the top of the screen to a floating notch.
    var inset: CGFloat = 0
}

enum Stage: Int, Comparable {
    case idle, wings, line, reply, detail
    static func < (a: Stage, b: Stage) -> Bool { a.rawValue < b.rawValue }
}

struct Metrics: Equatable {
    var stage: Stage
    var width: CGFloat
    var bar: CGFloat
    var height: CGFloat
    var corner: CGFloat
    var flare: CGFloat

    static let replyLines = 5
    static var replyFont: NSFont { .systemFont(ofSize: 13) }
    static let lineRow: CGFloat = 28
    static let detailRow: CGFloat = 23

    init(_ s: IslandState, _ place: Place) {
        let attached = !place.floating
        let housing = attached ? place.housing : .zero
        let inline = housing.width == 0
        stage = Self.stage(s, inline: inline)
        bar = inline ? (stage == .idle ? 30 : 38) : housing.height

        let gap = inline ? 0 : housing.width
        switch stage {
        case .idle: width = gap + (inline ? 118 : 72)
        case .wings: width = inline ? 342 : gap + 132
        case .line: width = max(gap + 160, 340)
        case .reply: width = max(gap + 180, 372)
        case .detail: width = max(gap + 300, 500)
        }
        switch stage {
        case .idle, .wings: height = bar
        case .line: height = bar + Self.lineRow
        case .reply: height = bar + 24 + Self.replyHeight(s.reply, width: width - 36) + 18
        case .detail: height = bar + 8 + Self.detailRow * 4 + 12
        }
        switch stage {
        case .idle: corner = inline ? bar / 2 : 11
        case .wings: corner = inline ? bar / 2 : 14
        case .line: corner = 20
        case .reply, .detail: corner = 28
        }
        // The outward curve where the notch meets the top edge of the screen.
        flare = attached ? (stage == .idle ? 6 : stage <= .line ? 9 : 13) : 0
    }

    private static func stage(_ s: IslandState, inline: Bool) -> Stage {
        guard s.open else { return .idle }
        guard s.compact else { return .detail }
        if s.showReply { return .reply }
        // Beside a camera there is no room for words, so they get a line of their own.
        // Listening to silence needs none.
        let silent = s.phase == .listening && s.detail.isEmpty && !s.announce
        return inline || silent ? .wings : .line
    }

    static func replyHeight(_ text: String, width: CGFloat) -> CGFloat {
        let font = replyFont
        let line = ceil(font.ascender - font.descender + font.leading)
        let box = (text as NSString).boundingRect(
            with: CGSize(width: width, height: .greatestFiniteMagnitude),
            options: [.usesLineFragmentOrigin, .usesFontLeading],
            attributes: [.font: font])
        let lines = max(1, min(CGFloat(replyLines), (box.height / line).rounded()))
        return lines * line
    }
}
