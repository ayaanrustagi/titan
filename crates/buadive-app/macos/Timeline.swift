import SwiftUI

/// One task from top to bottom. What you said is on the right, the answer is on the left.
struct Timeline: View {
    let run: RunPage
    let model: WindowModel

    static let column: CGFloat = 680

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: model.state.details ? 0 : 30) {
                if model.state.details {
                    ForEach(run.events) { event in
                        DetailRow(event: event, copy: { model.send(.copyEvent(event.id)) })
                        if event.id != run.events.last?.id { Divider() }
                    }
                    if isLive { Progress(state: model.state).padding(.top, 12) }
                } else {
                    let turns = Turn.all(in: run.events)
                    ForEach(turns) { turn in
                        TurnView(
                            turn: turn, live: isLive && turn.id == turns.last?.id && turn.end == nil ? model.state : nil,
                            copy: { model.send(.copyEvent($0)) })
                            .transition(Motion.calm ? .opacity : AnyTransition(.blurReplace(.downUp)))
                    }
                    if isLive, turns.last?.end != nil { Progress(state: model.state) }
                }
            }
            .frame(maxWidth: Self.column)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 28)
            .padding(.vertical, 22)
        }
        .scrollEdgeEffectStyle(.soft, for: .all)
        .defaultScrollAnchor(.bottom)
        .defaultScrollAnchor(.top, for: .alignment)
        .id("\(run.id) \(model.state.details)")
    }

    private var isLive: Bool { run.success == nil && model.state.running }
}

/// One thing that was asked, with everything that came of it.
struct Turn: Identifiable {
    var asked: [Event] = []
    var steps: [Event] = []
    var notes: [Event] = []
    var end: Event?
    var id = ""

    static func all(in events: [Event]) -> [Turn] {
        events.reduce(into: []) { turns, event in
            let isOver = turns.last.map { $0.end != nil } ?? true
            if isOver || event.role == "you" { turns.append(Turn(id: event.id)) }
            turns[turns.count - 1].take(event)
        }
    }

    private mutating func take(_ event: Event) {
        switch event.role {
        case "you": asked = [event]
        case "update":
            // The same sentence with more words in it, heard while it was still being said.
            if let last = asked.last, event.text.lowercased().hasPrefix(last.text.lowercased()) { asked.removeLast() }
            asked.append(event)
        case "action": steps.append(event)
        case "done", "stopped": end = event
        default: notes.append(event)
        }
    }
}

struct TurnView: View {
    let turn: Turn
    /// The state of the app while this is what it is busy with.
    let live: WindowState?
    let copy: (String) -> Void
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ForEach(turn.asked) { Bubble(text: $0.text).contextMenu(copying: $0, copy) }
            ForEach(turn.notes) { note($0).contextMenu(copying: $0, copy) }
            if let live {
                StepList(steps: turn.steps, copy: copy)
                Progress(state: live)
            } else {
                if let end = turn.end { answer(end).contextMenu(copying: end, copy) }
                if !turn.steps.isEmpty || time != nil { footer }
                if isOpen { StepList(steps: turn.steps, copy: copy).transition(.opacity) }
            }
        }
        .animation(Motion.calm ? nil : .smooth(duration: Beat.small), value: isOpen)
        .animation(Motion.calm ? nil : .smooth(duration: Beat.small), value: live == nil)
    }

    private var time: String? { Format.seconds(turn.end?.ms) }

    @ViewBuilder private func answer(_ event: Event) -> some View {
        if event.role == "stopped" {
            Label(event.text, systemImage: "stop.circle").foregroundStyle(.secondary)
        } else {
            Text(event.text).font(.title3).textSelection(.enabled)
        }
    }

    @ViewBuilder private func note(_ event: Event) -> some View {
        if event.role == "error" {
            Label {
                Text(event.text).textSelection(.enabled)
            } icon: {
                Image(systemName: "exclamationmark.triangle.fill").symbolRenderingMode(.multicolor)
            }
        } else {
            Text(event.text).font(.callout).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity).multilineTextAlignment(.center)
        }
    }

    /// One quiet line. The steps are behind it for whoever wants to know.
    @ViewBuilder private var footer: some View {
        let count = turn.steps.count
        let text = [count == 0 ? nil : count == 1 ? "1 step" : "\(count) steps", time].compactMap { $0 }.joined(separator: ", ")
        if count == 0 {
            Text(text).font(.callout).foregroundStyle(.secondary)
        } else {
            Button { isOpen.toggle() } label: {
                HStack(spacing: 5) {
                    Text(text).monospacedDigit()
                    Image(systemName: "chevron.right")
                        .font(.caption2.weight(.semibold))
                        .rotationEffect(.degrees(isOpen ? 90 : 0))
                }
                .font(.callout)
                .foregroundStyle(.secondary)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityHint(isOpen ? "Hides the steps" : "Shows the steps")
        }
    }
}

private extension View {
    func contextMenu(copying event: Event, _ copy: @escaping (String) -> Void) -> some View {
        contextMenu { Button("Copy") { copy(event.id) } }
    }
}

struct Bubble: View {
    let text: String

    var body: some View {
        Text(text)
            .textSelection(.enabled)
            .padding(.horizontal, 13)
            .padding(.vertical, 8)
            .glassEffect(.regular, in: .rect(cornerRadius: 18, style: .continuous))
            .frame(maxWidth: 460, alignment: .trailing)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .accessibilityLabel("You: \(text)")
    }
}

/// What was done, one short line each.
struct StepList: View {
    let steps: [Event]
    let copy: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(steps) { step in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Image(systemName: Tool.symbol(step.tool)).frame(width: 20).accessibilityHidden(true)
                    Text(step.text).lineLimit(1).truncationMode(.tail)
                }
                .foregroundStyle(.secondary)
                .contextMenu { Button("Copy") { copy(step.id) } }
                .transition(Motion.calm ? .opacity : AnyTransition(.blurReplace(.downUp)))
            }
        }
        .animation(Motion.calm ? nil : .smooth(duration: Beat.small), value: steps.count)
    }
}

enum Tool {
    static func symbol(_ tool: String?) -> String {
        switch tool ?? "" {
        case "open_url", "switch_tab": "safari"
        case "open_app", "app_control", "list_apps", "list_windows", "window_control", "focus_window", "minimize",
            "maximize", "restore", "close": "macwindow"
        case "open_path", "list_files", "read_file": "folder"
        case "click", "select", "toggle", "expand", "click_number": "cursorarrow.click"
        case "type_text", "hotkey", "press", "press_key", "keypress", "key", "hold_key", "escape": "keyboard"
        case "scroll": "arrow.up.arrow.down"
        case "drag", "drag_drop", "draw_strokes", "relative_move": "hand.draw"
        case "clipboard_read", "clipboard_write", "clipboard_copy_files": "doc.on.clipboard"
        case "screenshot", "snippet": "camera.viewfinder"
        case "annotate_screen", "highlight", "clear_annotations", "show_numbers", "hide_numbers": "pencil.and.outline"
        case "memory_save", "memory_search", "memory_read": "note.text"
        case "wait", "watch_dom": "clock"
        case "inspect": "eye"
        default: "checkmark"
        }
    }
}

/// The last line of a task that is still going: his plan if he has said one.
struct Progress: View {
    let state: WindowState

    private var text: String { state.thinking.isEmpty ? "Working…" : state.thinking }

    var body: some View {
        Text(text).lineLimit(2).contentTransition(.opacity)
            .animation(.smooth(duration: Beat.small), value: text)
    }
}

/// Everything that was recorded about one step.
struct DetailRow: View {
    let event: Event
    let copy: () -> Void
    @State private var hovering = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(event.role).foregroundStyle(event.role == "Error" ? .red : .secondary)
                    .frame(width: 62, alignment: .leading)
                Text(event.title ?? "").fontWeight(.medium).lineLimit(2).textSelection(.enabled)
                Spacer(minLength: 12)
                Button("Copy", systemImage: "doc.on.doc", action: copy)
                    .labelStyle(.iconOnly).buttonStyle(.borderless)
                    .opacity(hovering ? 1 : 0)
                Text(when).font(.callout).monospacedDigit().foregroundStyle(.tertiary)
            }
            if let arguments = event.arguments { code(arguments) }
            if !event.text.isEmpty {
                if event.code == true {
                    code(event.text)
                } else {
                    Text(event.text).foregroundStyle(.secondary).textSelection(.enabled).padding(.leading, 72)
                }
            }
        }
        .padding(.vertical, 12)
        .contentShape(.rect)
        .onHover { hovering = $0 }
        .contextMenu { Button("Copy Step", action: copy) }
        .accessibilityElement(children: .contain)
    }

    private func code(_ text: String) -> some View {
        Text(text)
            .font(.system(.callout, design: .monospaced))
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(11)
            .background(.quinary, in: .rect(cornerRadius: 9, style: .continuous))
            .padding(.leading, 72)
    }

    private var when: String {
        let time = event.at.map { Date(timeIntervalSince1970: $0 / 1000).formatted(date: .omitted, time: .standard) }
        return [Format.seconds(event.ms), time].compactMap { $0 }.joined(separator: "   ")
    }
}
