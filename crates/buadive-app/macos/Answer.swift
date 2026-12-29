// An answer on an empty part of the screen. caption.rs finds the place, breaks the lines and sets the pace.
import AppKit
import SwiftUI

struct Answer: Decodable, Equatable {
    /// The top left corner on the screen, counted from the top.
    var x: CGFloat = 0
    var y: CGFloat = 0
    var width: CGFloat = 0
    /// Only what has been written so far.
    var lines: [String] = []
}

@MainActor @Observable
final class AnswerModel {
    var answer = Answer()
    var isShown = false
}

struct AnswerView: View {
    let model: AnswerModel
    /// Room around the sheet for its shadow.
    static let margin: CGFloat = 30
    static let line: CGFloat = 25

    var body: some View {
        let answer = model.answer
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(answer.lines.enumerated()), id: \.offset) { _, line in
                Text(line)
                    .font(.system(size: 16, weight: .medium))
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .frame(height: Self.line)
                    .transition(.opacity)
            }
        }
        .frame(width: answer.width, alignment: .leading)
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .modifier(FloatingGlass(shape: .rect(cornerRadius: 22, style: .continuous)))
        .scaleEffect(model.isShown || Motion.calm ? 1 : 0.94, anchor: .top)
        .opacity(model.isShown ? 1 : 0)
        .padding(Self.margin)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

@MainActor
enum AnswerPanel {
    static let model = AnswerModel()
    /// caption.rs looks for this name to read the screen without the answer on it.
    static let panel = Overlay.makePanel("Titan Answer", AnswerView(model: model), size: size)
    static let size = CGSize(width: 500, height: 600)
    private static var leaving: Task<Void, Never>?

    static func show(_ next: Answer) {
        leaving?.cancel()
        let moved = next.x != model.answer.x || next.y != model.answer.y || next.width != model.answer.width
        if !model.isShown || moved {
            model.isShown = false
            model.answer = next
            let corner = Overlay.flip(CGPoint(x: next.x - AnswerView.margin, y: next.y - AnswerView.margin))
            panel.setFrame(CGRect(x: corner.x, y: corner.y - size.height, width: size.width, height: size.height), display: false)
            panel.orderFrontRegardless()
            withAnimation(Motion.grow) { model.isShown = true }
        } else {
            withAnimation(Motion.words) { model.answer = next }
        }
    }

    static func hide() {
        guard model.isShown else { return }
        withAnimation(.easeOut(duration: 0.2)) { model.isShown = false }
        leaving?.cancel()
        leaving = Task {
            try? await Task.sleep(for: .seconds(0.25))
            if !Task.isCancelled { panel.orderOut(nil) }
        }
    }
}

/// Without text the answer goes away.
@MainActor @_cdecl("bua_answer")
func buaAnswer(_ json: UnsafePointer<CChar>?) {
    guard let json, let next = try? JSONDecoder().decode(Answer.self, from: Data(String(cString: json).utf8)) else {
        return AnswerPanel.hide()
    }
    AnswerPanel.show(next)
}
