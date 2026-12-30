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
    var phase = Phase.muted
    /// `title` and `detail` say in words what the picture shows. VoiceOver reads them, and almost nothing else does.
    var title = ""
    var detail = ""
    /// `detail` is what the user is saying right now.
    var live = false
    var goal = ""
    var tools = ""
    /// The last steps, the newest at the end.
    var history: [String] = []
    var reply = ""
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

    static let replyLines = 3
    static var replyFont: NSFont { .systemFont(ofSize: 14, weight: .medium) }
    static let lineRow: CGFloat = 28
    static let edge: CGFloat = 20

    /// Under the pointer it makes room for the buttons.
    init(_ s: IslandState, _ place: Place, hovering: Bool = false) {
        let attached = !place.floating
        let housing = attached ? place.housing : .zero
        let inline = housing.width == 0
        stage = Self.stage(s)
        bar = inline ? (stage == .idle ? 32 : 40) : housing.height

        let gap = inline ? 0 : housing.width
        switch stage {
        case .idle: width = inline ? 48 : gap + 72
        case .wings: width = gap + (inline ? 28 : 0) + (hovering ? 140 : 100)
        case .line: width = max(gap + 110, 240)
        case .reply: width = max(gap + 140, 330)
        case .detail: width = max(gap + 180, 380)
        }
        switch stage {
        case .idle, .wings: height = bar
        case .line: height = bar + Self.lineRow
        case .reply: height = bar + 4 + Self.replyHeight(s.reply, width: width - Self.edge * 2) + 18
        case .detail: height = bar + 80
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

    /// Pictures say it all, except an answer and a problem that somebody has to do something about.
    private static func stage(_ s: IslandState) -> Stage {
        guard s.open else { return .idle }
        guard s.compact else { return .detail }
        if s.showReply { return .reply }
        return s.phase == .problem || s.phase == .network ? .line : .wings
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
