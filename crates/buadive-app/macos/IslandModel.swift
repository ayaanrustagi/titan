import AppKit
import SwiftUI

/// Values match `Input::from_code` in notch/macos.rs.
enum IslandEvent: Int32 {
    case press = 1, stop, hideReply, toggleMode, toggleMic, enter, leave
}

@MainActor @Observable
final class IslandModel {
    private(set) var state = IslandState()
    private(set) var place = Place()
    private(set) var levels = [CGFloat](repeating: 0, count: IslandModel.bars)
    private(set) var hovering = false
    @ObservationIgnored var send: (IslandEvent) -> Void = { _ in }
    /// Where to go once the pointer has left him.
    @ObservationIgnored private var waiting: Place?

    static let bars = 5
    var metrics: Metrics { Metrics(state, place, hovering: hovering) }

    func show(_ next: IslandState) {
        guard next != state else { return }
        let (from, to) = (metrics, Metrics(next, place, hovering: hovering))
        withAnimation(Motion.between(from, to)) { state = next }
    }

    func point(_ inside: Bool) {
        withAnimation(Motion.resize) { hovering = inside }
        if !inside, let waiting { go(to: waiting) }
        send(inside ? .enter : .leave)
    }

    /// `pointer` counts like `Seat`. He does not slip away from under it, unless the other island
    /// comes over him.
    func move(to next: Place, pointer: CGPoint? = nil) {
        waiting = nil
        guard next != place else { return }
        let own = metrics
        let isCovered = next.neighbour.map {
            CGRect(x: $0.left, y: 0, width: $0.right - $0.left, height: $0.bottom).intersects(own.frame)
        }
        if let pointer, !own.seat.isAway, own.frame.contains(pointer), isCovered != true {
            waiting = next
        } else {
            go(to: next)
        }
    }

    private func go(to next: Place) {
        waiting = nil
        withAnimation(Motion.resize) { place = next }
    }

    /// The microphone reports sixteen bands. Five bars read better at this size.
    func hear(_ bands: [Float]) {
        let per = max(1, bands.count / Self.bars)
        let next = (0..<Self.bars).map { bar -> CGFloat in
            let group = bands.dropFirst(bar * per).prefix(per)
            return CGFloat(min(1, max(0, group.max() ?? 0)))
        }
        guard next != levels else { return }
        withAnimation(Motion.level) { levels = next }
    }
}

/// Every movement is a spring, so one that is interrupted carries its speed into the next.
@MainActor
enum Motion {
    static var calm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

    static let level = Animation.spring(duration: 0.16, bounce: 0)
    static var grow: Animation { calm ? .smooth(duration: 0.2) : .spring(duration: 0.46, bounce: 0.26) }
    static var shrink: Animation { calm ? .smooth(duration: 0.2) : .spring(duration: 0.42, bounce: 0.14) }
    static var resize: Animation { calm ? .smooth(duration: 0.2) : .spring(duration: 0.38, bounce: 0.12) }
    static var press: Animation { .spring(duration: 0.26, bounce: 0.3) }
    static var words: Animation { .smooth(duration: 0.24) }

    static func between(_ a: Metrics, _ b: Metrics) -> Animation {
        if a.stage == b.stage { return a.height == b.height ? words : resize }
        return a.stage < b.stage ? grow : shrink
    }

    /// Old words blur away before the new ones come into focus, so the two never overlap.
    static var content: AnyTransition {
        guard !calm else { return .opacity }
        return .asymmetric(
            insertion: AnyTransition(.blurReplace(.downUp)).animation(.smooth(duration: 0.32).delay(0.09)),
            removal: AnyTransition(.blurReplace(.downUp)).animation(.easeOut(duration: 0.12)))
    }
}
