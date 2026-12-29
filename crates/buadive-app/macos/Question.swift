// The question before something is sent, posted or deleted. confirm.rs owns the window, the clicks and
// the keys, so nothing here can answer. This only draws.
import AppKit
import SwiftUI

struct Question: Decodable, Equatable {
    struct Button: Decodable, Equatable, Identifiable {
        var id = ""
        var x: CGFloat = 0
        var y: CGFloat = 0
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    /// What will be typed, run or opened. confirm.rs has already broken it into rows that fit.
    struct Detail: Decodable, Equatable {
        var y: CGFloat = 0
        var height: CGFloat = 0
        var padding: CGFloat = 0
        var noteHeight: CGFloat = 0
        var start: [String] = []
        /// How many characters are missing between `start` and `end`.
        var hidden = 0
        var end: [String] = []
        /// Where Enter is pressed.
        var note = ""
    }

    var action = ""
    var target = ""
    var detail: Detail?
    var hint = ""
    /// The button under the pointer.
    var hover = ""
    var buttons: [Button] = []
}

@MainActor @Observable
final class QuestionModel {
    static let shared = QuestionModel()
    var question = Question()
}

struct QuestionView: View {
    let model: QuestionModel
    @State private var arrived = false

    var body: some View {
        let q = model.question
        ZStack(alignment: .topLeading) {
            HStack(alignment: .top, spacing: 13) {
                Image(systemName: "hand.raised.fill")
                    .font(.system(size: 22))
                    .foregroundStyle(.tint)
                    .frame(width: 30, height: 34)
                VStack(alignment: .leading, spacing: 3) {
                    Text(q.action).font(.headline).lineLimit(q.detail == nil ? 2 : 1)
                    Text(q.target).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 20)
            .padding(.top, 18)
            if let detail = q.detail {
                inset(detail)
            }
            Text(q.hint)
                .font(.callout)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle) // Its end says what to do.
                .contentTransition(.opacity)
                .padding(.leading, q.detail == nil ? 63 : 30)
                .padding(.top, (q.buttons.first?.y ?? 118) - 32)
                .padding(.trailing, 20)
            ForEach(q.buttons) { button in
                label(button.id, hovered: q.hover == button.id)
                    .frame(width: button.width, height: button.height)
                    .offset(x: button.x, y: button.y)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .glassEffect(.regular, in: .rect(cornerRadius: 28, style: .continuous))
        .scaleEffect(arrived ? 1 : 0.92, anchor: .top)
        .opacity(arrived ? 1 : 0)
        .animation(Motion.press, value: q.hover)
        .animation(Motion.words, value: q.hint)
        .onAppear { withAnimation(Motion.grow) { arrived = true } }
        .accessibilityElement(children: .combine)
    }

    private func inset(_ detail: Question.Detail) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            rows(detail.start)
            if detail.hidden > 0 {
                HStack(spacing: 8) {
                    Rectangle().fill(.separator).frame(height: 1)
                    Text("\(detail.hidden.formatted()) characters not shown").fixedSize()
                    Rectangle().fill(.separator).frame(height: 1)
                }
                .font(.caption)
                .foregroundStyle(.secondary)
                .frame(maxHeight: .infinity)
            }
            rows(detail.end)
            if !detail.note.isEmpty {
                Label(detail.note, systemImage: "return")
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                    .frame(height: detail.noteHeight, alignment: .bottom)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 12)
        .padding(.vertical, detail.padding)
        .frame(height: detail.height)
        .background(.quaternary.opacity(0.6), in: .rect(cornerRadius: 12, style: .continuous))
        .padding(.horizontal, 18)
        .padding(.top, detail.y)
    }

    /// Unusual characters can be wider than confirm.rs counted. They shrink, so that none is cut off.
    private func rows(_ rows: [String]) -> some View {
        ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
            Text(row)
                .font(.system(size: 12, design: .monospaced))
                .lineLimit(1)
                .minimumScaleFactor(0.4)
                .frame(maxHeight: .infinity)
                .clipped()
        }
    }

    private func label(_ id: String, hovered: Bool) -> some View {
        let main = id == "allow"
        let title = switch id {
        case "allow": "Allow"
        case "deny": "Don’t Allow"
        default: "Allow All Until I Quit"
        }
        return Text(title)
            .fontWeight(main ? .semibold : .regular)
            .foregroundStyle(main ? AnyShapeStyle(Color.onAccent) : AnyShapeStyle(.primary))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(main ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.quaternary), in: .capsule)
            .background(hovered && !main ? AnyShapeStyle(.quaternary) : AnyShapeStyle(.clear), in: .capsule)
            .brightness(hovered && main ? 0.08 : 0)
            .scaleEffect(hovered ? 1.03 : 1)
    }
}

/// Lets every click fall through to the view in confirm.rs that checks who clicked.
final class QuestionHost: NSHostingView<QuestionView> {
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

/// The caller owns the returned NSView.
@MainActor @_cdecl("bua_question_view")
func buaQuestionView() -> UnsafeMutableRawPointer {
    let host = QuestionHost(rootView: QuestionView(model: .shared))
    host.sizingOptions = []
    host.safeAreaRegions = []
    return Unmanaged.passRetained(host as NSView).toOpaque()
}

@MainActor @_cdecl("bua_question_update")
func buaQuestionUpdate(_ json: UnsafePointer<CChar>) -> Bool {
    guard let next = try? JSONDecoder().decode(Question.self, from: Data(String(cString: json).utf8)) else { return false }
    QuestionModel.shared.question = next
    return true
}
