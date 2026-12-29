import SwiftUI

/// One task from top to bottom. What you said is on the right, what was done is on the left.
struct Timeline: View {
    let run: RunPage
    let model: WindowModel

    static let column: CGFloat = 680

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: model.state.details ? 0 : 18) {
                if model.state.details {
                    ForEach(run.events) { event in
                        DetailRow(event: event, copy: { model.send(.copyEvent(event.id)) })
                        if event.id != run.events.last?.id { Divider() }
                    }
                } else {
                    ForEach(blocks) { block in
                        BlockView(block: block, copy: { model.send(.copyEvent($0)) })
                            .transition(Motion.calm ? .opacity : AnyTransition(.blurReplace(.downUp)))
                    }
                }
                if run.success == nil, model.state.running {
                    Progress(status: model.state.status, thinking: model.state.thinking)
                        .padding(.top, model.state.details ? 12 : 0)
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

    /// Steps that follow each other share one box.
    private var blocks: [Block] {
        run.events.reduce(into: []) { blocks, event in
            if event.role == "action", blocks.last?.role == "action" {
                blocks[blocks.count - 1].events.append(event)
            } else {
                blocks.append(Block(role: event.role, events: [event]))
            }
        }
    }
}

struct Block: Identifiable {
    var role: String
    var events: [Event]
    var id: String { events.first?.id ?? "" }
}

struct BlockView: View {
    let block: Block
    let copy: (String) -> Void

    var body: some View {
        if block.role == "action" {
            StepBox(steps: block.events, copy: copy)
        } else if let event = block.events.first {
            line(event).contextMenu { Button("Copy") { copy(event.id) } }
        }
    }

    @ViewBuilder private func line(_ event: Event) -> some View {
        switch block.role {
        case "you", "update": Bubble(text: event.text)
        case "handoff":
            Text(event.text).font(.callout).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity).multilineTextAlignment(.center)
        case "thinking":
            Text(event.text).foregroundStyle(.secondary).textSelection(.enabled)
        case "error":
            Label {
                Text(event.text).textSelection(.enabled)
            } icon: {
                Image(systemName: "exclamationmark.triangle.fill").symbolRenderingMode(.multicolor)
            }
        case "stopped":
            Label(event.text, systemImage: "stop.circle").foregroundStyle(.secondary)
        default:
            VStack(alignment: .leading, spacing: 5) {
                Text(event.text).font(.title3).textSelection(.enabled)
                if let time = Format.seconds(event.ms) {
                    Text("Done in \(time)").font(.callout).foregroundStyle(.secondary)
                }
            }
        }
    }
}

struct Bubble: View {
    let text: String

    var body: some View {
        Text(text)
            .textSelection(.enabled)
            .foregroundStyle(Color.onAccent)
            .padding(.horizontal, 13)
            .padding(.vertical, 8)
            .background(Color.accentColor.gradient, in: .rect(cornerRadius: 18, style: .continuous))
            .glassEffect(.clear, in: .rect(cornerRadius: 18, style: .continuous))
            .frame(maxWidth: 460, alignment: .trailing)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .accessibilityLabel("You: \(text)")
    }
}

struct StepBox: View {
    let steps: [Event]
    let copy: (String) -> Void

    var body: some View {
        VStack(spacing: 0) {
            ForEach(steps) { step in
                HStack(alignment: .firstTextBaseline, spacing: 11) {
                    Image(systemName: Tool.symbol(step.tool))
                        .foregroundStyle(.secondary)
                        .frame(width: 20)
                        .accessibilityHidden(true)
                    Text(step.text).lineLimit(4).textSelection(.enabled)
                    Spacer(minLength: 12)
                    if let time = Format.seconds(step.ms) {
                        Text(time).font(.callout).monospacedDigit().foregroundStyle(.tertiary)
                    }
                }
                .padding(.horizontal, 13)
                .padding(.vertical, 9)
                .contextMenu { Button("Copy") { copy(step.id) } }
                if step.id != steps.last?.id { Divider().padding(.leading, 44) }
            }
        }
        .glassSheet(18)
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

/// The last line of a task that is still going.
struct Progress: View {
    let status: String
    let thinking: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            ProgressView().controlSize(.small)
            VStack(alignment: .leading, spacing: 4) {
                Text(status.isEmpty ? "Working…" : status).contentTransition(.opacity)
                if !thinking.isEmpty {
                    Text(thinking).font(.callout).foregroundStyle(.secondary).lineLimit(3).contentTransition(.opacity)
                }
            }
        }
        .animation(.smooth(duration: 0.25), value: status)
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
