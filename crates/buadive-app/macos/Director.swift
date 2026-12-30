// Knows the mood, where it was called from, and where Titan looks. The drawing does the rest.
import SwiftUI

@MainActor @Observable
final class Director {
    private(set) var mood = Mood.ready
    /// Counts the changes of mood, so that each one can set off a movement.
    private(set) var turn = 0
    private(set) var pokes = 0
    /// The press that led to this mood, in the window. Light runs over the helmet from there.
    private(set) var from: CGPoint?
    /// Where the eyes look, from -1 to 1 each way.
    var look = CGPoint.zero
    @ObservationIgnored private var pressed: (spot: CGPoint, at: Date)?

    func press(at spot: CGPoint) { pressed = (spot, .now) }

    func show(_ next: Mood) {
        guard next != mood else { return }
        from = pressed.flatMap { Date.now.timeIntervalSince($0.at) < 2 ? $0.spot : nil }
        pressed = nil
        mood = next
        turn += 1
    }

    func poke() { pokes += 1 }
}
