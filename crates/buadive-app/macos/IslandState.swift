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
    /// Always floating while there is one.
    var neighbour: Neighbour?
}

/// The island of another app that has the camera, see notch/neighbour.rs. Distances are from the middle
/// of the screen's top edge.
struct Neighbour: Equatable {
    var left: CGFloat
    var right: CGFloat
    var bottom: CGFloat
    /// Free space in the menu bar to the left of it, and the height of that bar.
    var room: CGFloat
    var row: CGFloat
    /// The bottom of the space that Titan can use.
    var floor: CGFloat

    static let gap: CGFloat = 6
    /// Titan's width in the menu bar: asleep, awake, and with the pointer on him.
    static let (asleep, awake, pointed): (CGFloat, CGFloat, CGFloat) = (36, 92, 122)
}

/// Where the middle of his top edge is, from the middle of the screen's top edge.
enum Seat: Equatable {
    /// Around the camera, or floating by that much below the edge.
    case middle(CGFloat)
    /// In the menu bar, next to the other island.
    case beside(CGPoint)
    /// Hanging under the other island.
    case under(CGPoint)
    /// The menus need the space, and there is nothing to say.
    case away(CGPoint)

    var point: CGPoint {
        switch self {
        case .middle(let inset): CGPoint(x: 0, y: inset)
        case .beside(let point), .under(let point), .away(let point): point
        }
    }
    var isAway: Bool { if case .away = self { true } else { false } }
    var isBeside: Bool { if case .beside = self { true } else { false } }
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
    var seat: Seat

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
        seat = .middle(attached ? 0 : place.inset)
        if let other = place.neighbour { sit(by: other, hovering: hovering) }
    }

    /// Counted like `Seat`.
    var frame: CGRect {
        CGRect(x: seat.point.x - width / 2, y: seat.point.y, width: width, height: height)
    }

    /// Small, he fits in the menu bar beside the other island. Anything larger hangs under it.
    private mutating func sit(by other: Neighbour, hovering: Bool) {
        let centre = (other.left + other.right) / 2
        // Room for the buttons too, or he would jump away from under the pointer.
        let needed = Neighbour.gap * 2 + (stage == .idle ? Neighbour.asleep : Neighbour.pointed)
        if stage <= .wings, needed <= other.room {
            width = stage == .idle ? Neighbour.asleep : hovering ? Neighbour.pointed : Neighbour.awake
            height = min(26, max(22, other.row - 2))
            bar = height
            corner = height / 2
            seat = .beside(CGPoint(
                x: other.left - Neighbour.gap - width / 2, y: max(0, (other.row - height) / 2)))
        } else if stage == .idle {
            seat = .away(CGPoint(x: centre, y: 0))
        } else {
            if stage == .detail {
                // The first row only holds the buttons, so there is no camera to clear.
                height -= bar - 24
                bar = 24
            }
            // Below a very tall page he covers the end of it instead of leaving the screen.
            let lowest = other.floor - height - Neighbour.gap
            seat = .under(CGPoint(x: centre, y: min(other.bottom + Neighbour.gap, lowest)))
        }
    }

    /// Pictures say it all, except an answer and a problem that somebody has to do something about.
    private static func stage(_ s: IslandState) -> Stage {
        guard s.open else { return .idle }
        if s.showReply { return .reply }
        guard s.compact else { return .detail }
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
