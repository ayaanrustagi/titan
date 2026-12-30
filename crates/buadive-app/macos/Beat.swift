// The timing. One curve for things that travel, one spring for things that live.
import SwiftUI

enum Beat {
    static let press = 0.09, small = 0.28, big = 0.45, sweep = 0.72

    static func travel(_ seconds: Double) -> Animation { .timingCurve(0.21, 0.06, 0.15, 0.99, duration: seconds) }
    static func alive(_ seconds: Double) -> Animation { .timingCurve(0.34, 1.56, 0.64, 1, duration: seconds) }
}
