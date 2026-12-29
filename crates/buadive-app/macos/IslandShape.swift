import SwiftUI

/// The black body of the notch. Attached, it is square at the top and curves outwards into the
/// screen edge, like the camera housing. Floating, it is round all the way.
struct IslandShape: Shape {
    var corner: CGFloat
    var top: CGFloat
    var flare: CGFloat

    var animatableData: AnimatablePair<CGFloat, AnimatablePair<CGFloat, CGFloat>> {
        get { .init(corner, .init(top, flare)) }
        set { (corner, top, flare) = (newValue.first, newValue.second.first, newValue.second.second) }
    }

    func path(in rect: CGRect) -> Path {
        let flare = max(0, flare)
        let body = rect.insetBy(dx: flare, dy: 0)
        guard body.width > 0, body.height > 0 else { return Path() }
        let most = min(body.width, body.height) / 2
        // Attached, only the bottom is round, so it may use the full height.
        let bottom = max(0, min(corner, top > 0 ? most : min(body.width / 2, body.height)))
        let upper = max(0, min(top, most))
        var path = UnevenRoundedRectangle(
            topLeadingRadius: upper, bottomLeadingRadius: bottom,
            bottomTrailingRadius: bottom, topTrailingRadius: upper, style: .continuous
        ).path(in: body)
        if flare > 0.1 {
            path.move(to: CGPoint(x: body.minX - flare, y: rect.minY))
            path.addQuadCurve(to: CGPoint(x: body.minX, y: rect.minY + flare), control: CGPoint(x: body.minX, y: rect.minY))
            path.addLine(to: CGPoint(x: body.minX, y: rect.minY))
            path.closeSubpath()
            path.move(to: CGPoint(x: body.maxX + flare, y: rect.minY))
            path.addLine(to: CGPoint(x: body.maxX, y: rect.minY))
            path.addLine(to: CGPoint(x: body.maxX, y: rect.minY + flare))
            path.addQuadCurve(to: CGPoint(x: body.maxX + flare, y: rect.minY), control: CGPoint(x: body.maxX, y: rect.minY))
            path.closeSubpath()
        }
        return path
    }
}
