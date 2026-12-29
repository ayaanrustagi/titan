import SwiftUI

struct MainWindow: View {
    @Bindable var model: WindowModel

    var body: some View {
        NavigationSplitView {
            TaskList(model: model)
                .navigationSplitViewColumnWidth(min: 210, ideal: 250, max: 340)
        } detail: {
            TaskPage(model: model)
                .navigationSplitViewColumnWidth(min: 460, ideal: 760)
        }
        .frame(minWidth: 720, minHeight: 460)
        .background { WindowGlass() }
        .sheet(isPresented: .constant(model.state.setup != nil)) {
            WelcomeView(model: model).interactiveDismissDisabled().presentationPreventsAppTermination(false)
        }
        .modifier(ClearQuestion(isAsked: $model.confirmsClear) { model.send(.clearMemory) })
    }
}

/// The question before everything the app remembers goes.
struct ClearQuestion: ViewModifier {
    @Binding var isAsked: Bool
    let clear: () -> Void

    func body(content: Content) -> some View {
        content.alert("Clear everything Titan remembers?", isPresented: $isAsked) {
            Button("Clear Memory", role: .destructive, action: clear)
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This removes its notes, long-term memory, recent tabs and session log from this Mac. You can’t undo this.")
        }
    }
}

/// Earlier tasks, grouped by day the way Notes and Mail do it.
struct TaskList: View {
    let model: WindowModel

    private var selection: Binding<String?> {
        Binding(get: { model.state.run?.id }, set: { if let id = $0 { model.send(.selectRun(id)) } })
    }

    var body: some View {
        List(selection: selection) {
            ForEach(days, id: \.name) { day in
                Section(day.name) {
                    ForEach(day.runs) { TaskRow(run: $0) }
                }
            }
        }
        .overlay {
            if model.state.runs.isEmpty {
                ContentUnavailableView {
                    Text("No Tasks").font(.title3)
                } description: {
                    Text("Tasks you run appear here.")
                }
            }
        }
        .contextMenu {
            Button("New Task") { model.send(.newTask) }
            Divider()
            Button("Clear Memory…") { model.confirmsClear = true }
        }
    }

    private var days: [(name: String, runs: [RunRow])] {
        let calendar = Calendar.current
        var groups: [(name: String, runs: [RunRow])] = []
        for run in model.state.runs {
            let name = calendar.isDateInToday(run.date) ? "Today"
                : calendar.isDateInYesterday(run.date) ? "Yesterday"
                : run.date.formatted(.dateTime.day().month(.wide))
            if groups.last?.name == name {
                groups[groups.count - 1].runs.append(run)
            } else {
                groups.append((name, [run]))
            }
        }
        return groups
    }
}

struct TaskRow: View {
    let run: RunRow

    var body: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(run.goal).lineLimit(1)
                Text(caption).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            if run.running {
                ProgressView().controlSize(.small)
            } else if run.success == false {
                Image(systemName: "xmark.circle").foregroundStyle(.secondary).accessibilityLabel("Stopped")
            }
        }
        .padding(.vertical, 3)
    }

    private var caption: String {
        let what = run.commands > 1 ? "\(run.commands) commands" : run.model
        return [run.date.formatted(date: .omitted, time: .shortened), what].joined(separator: "  ")
    }
}

struct TaskPage: View {
    @Bindable var model: WindowModel

    private var state: WindowState { model.state }

    var body: some View {
        Group {
            if let run = state.run {
                Timeline(run: run, model: model)
            } else {
                EmptyPage(shortcut: Format.keys(state.shortcut.keys))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .safeAreaInset(edge: .bottom, spacing: 0) { Composer(model: model) }
        .navigationTitle(state.run?.goal ?? "Titan")
        .navigationSubtitle(subtitle)
        .toolbar { tools }
    }

    private var subtitle: String {
        guard let run = state.run else { return state.model.name }
        let result = run.success.map { $0 ? "Completed" : "Stopped" } ?? "Running"
        var parts = [result, run.model]
        if let time = Format.seconds(run.ms) { parts.append(time) }
        if run.id == state.runs.first?.id, run.model != state.model.name { parts.append("next: \(state.model.name)") }
        return parts.joined(separator: ", ")
    }

    @ToolbarContentBuilder private var tools: some ToolbarContent {
        if let run = state.run {
            ToolbarItem {
                Picker("View", selection: Binding(get: { state.details }, set: { model.send(.details($0)) })) {
                    Text("Summary").tag(false)
                    Text("Details").tag(true)
                }
                .pickerStyle(.segmented)
                .help("Show the summary or every step")
            }
            ToolbarItem {
                Menu("Copy", systemImage: "doc.on.doc") {
                    Button("Copy as Markdown") { model.send(.copyRun(run.id, json: false)) }
                    Button("Copy as JSON") { model.send(.copyRun(run.id, json: true)) }
                }
                .help("Copy this task")
            }
        }
        ToolbarItem {
            Button("New Task", systemImage: "square.and.pencil") { model.send(.newTask) }
                .help("Start a new task")
        }
    }
}

struct EmptyPage: View {
    let shortcut: String

    var body: some View {
        VStack(spacing: 14) {
            Emblem(size: 92)
            Text("What can I do for you?").font(.title).fontWeight(.semibold)
            Text("Type below, or press \(shortcut) and speak.")
                .font(.title3).foregroundStyle(.secondary)
        }
        .multilineTextAlignment(.center)
        .padding(40)
    }
}
