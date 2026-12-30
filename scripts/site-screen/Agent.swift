import AppKit
import SwiftUI

/// Titan's own pointer with the name of what he is doing, as the app draws it (macos/Pointer.swift).
enum AgentPart: String, CaseIterable {
    case arrow, open, pick

    var words: String {
        switch self {
        case .arrow: ""
        case .open: "Clicking \"System Settings\""
        case .pick: "Clicking \"Dark\""
        }
    }
}

/// One part of it, twice as large as on the screen, so that it stays sharp when the camera is close.
struct AgentPointer: View {
    let part: AgentPart
    static let zoom: CGFloat = 2
    static let edge: CGFloat = 20

    var body: some View {
        Group {
            if part == .arrow { arrow } else { tag }
        }
        .padding(Self.edge)
    }

    private var arrow: some View {
        AgentArrow()
            .fill(LinearGradient(colors: [.white, Color(white: 0.87)], startPoint: .top, endPoint: .bottom))
            .stroke(Color.black.opacity(0.78), style: StrokeStyle(lineWidth: 1.4 * Self.zoom, lineJoin: .round))
            .frame(width: 24 * Self.zoom, height: 28 * Self.zoom)
            .shadow(color: .black.opacity(0.28), radius: 3 * Self.zoom, y: 1.5 * Self.zoom)
    }

    private var tag: some View {
        Text(part.words)
            .font(.system(size: 13 * Self.zoom, weight: .medium))
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 12 * Self.zoom)
            .frame(height: 28 * Self.zoom)
            .glassEffect(.regular, in: .capsule)
    }
}

private struct AgentArrow: Shape {
    func path(in rect: CGRect) -> Path {
        let scale = CGAffineTransform(scaleX: rect.width / 24, y: rect.height / 28)
        var path = Path()
        path.move(to: CGPoint(x: 0, y: 2))
        path.addQuadCurve(to: CGPoint(x: 2.5, y: 0.8), control: CGPoint(x: 0, y: -1))
        path.addLine(to: CGPoint(x: 22, y: 15))
        path.addQuadCurve(to: CGPoint(x: 20.5, y: 17.2), control: CGPoint(x: 24, y: 17))
        path.addLine(to: CGPoint(x: 13, y: 18))
        path.addQuadCurve(to: CGPoint(x: 10, y: 20), control: CGPoint(x: 11, y: 18))
        path.addLine(to: CGPoint(x: 5.5, y: 26))
        path.addQuadCurve(to: CGPoint(x: 2.8, y: 25), control: CGPoint(x: 3, y: 29))
        path.closeSubpath()
        return path.applying(scale)
    }
}
