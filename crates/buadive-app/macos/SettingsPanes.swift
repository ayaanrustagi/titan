import SwiftUI

/// One page of Settings. The window sizes itself to it.
struct SettingsPane: View {
    let page: SettingsPage
    let model: WindowModel

    var body: some View {
        Form {
            switch page {
            case .general: GeneralPane(model: model)
            case .model: ModelPane(model: model)
            case .voice: VoicePane(model: model)
            case .permissions: PermissionsPane(model: model)
            case .account: AccountPane(model: model)
            case .advanced: AdvancedPane(model: model)
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .scrollDisabled(true)
        .fixedSize(horizontal: false, vertical: true)
        .frame(width: 580)
        .overlay(alignment: .bottom) {
            if let message = model.message {
                Text(message)
                    .font(.callout)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 9)
                    .glassEffect(.regular, in: .capsule)
                    .padding(14)
                    .transition(Motion.calm ? .opacity : .opacity.combined(with: .move(edge: .bottom)))
            }
        }
        .background { WindowGlass() }
        .tint(.titan)
    }
}

/// A switch with a line that says what it does.
struct Setting: View {
    let title: String
    let about: String
    let isOn: Binding<Bool>

    init(_ title: String, _ about: String, _ isOn: Binding<Bool>) {
        (self.title, self.about, self.isOn) = (title, about, isOn)
    }

    var body: some View {
        Toggle(isOn: isOn) {
            Text(title)
            Text(about)
        }
    }
}

struct GeneralPane: View {
    let model: WindowModel
    @State private var asksClear = false

    var body: some View {
        Section("Notch") {
            Picker("Style", selection: Binding(
                get: { model.state.detailedNotch }, set: { model.send(.notchStyle(detailed: $0)) }
            )) {
                Text("Compact").tag(false)
                Text("Detailed").tag(true)
            }
            .pickerStyle(.segmented)
            Setting("Float below the menu bar", "Shows a separate glass panel instead of growing out of the camera housing.",
                    model.toggle(.floatingNotch))
            Setting("Hide the notch", "Shortcuts, the menu bar icon and Esc to stop still work.", model.toggle(.hideNotch))
            Setting("Show answers on screen",
                    "Writes replies on an empty part of the screen instead of in the notch. Press Esc to hide one.",
                    model.toggle(.answersOnScreen))
        }
        Section("Microphone Shortcut") { ShortcutRow(model: model) }
        Section("App") {
            Setting("Start at login", "Opens quietly, with only the notch and the menu bar icon.", model.toggle(.startAtLogin))
            Setting("Keep running when the window closes", "The notch and shortcuts stay on. Quit from the menu bar icon.",
                    model.toggle(.closeToMenuBar))
            Setting("Show the agent’s pointer", "Shows what is being done, next to where it happens.", model.toggle(.agentCursor))
        }
        Section {
            LabeledContent {
                Button("Clear Memory…", role: .destructive) { asksClear = true }
                    .modifier(ClearQuestion(isAsked: $asksClear) { model.send(.clearMemory) })
            } label: {
                Text("Memory")
                Text("Notes, long-term memory, recent tabs and the session log. Kept on this Mac.")
            }
            LabeledContent("Setup") {
                Button("Show Welcome Pages") {
                    model.send(.setup(0))
                    model.send(.open)
                }
            }
        }
    }
}

struct ShortcutRow: View {
    let model: WindowModel

    private var shortcut: Shortcut { model.state.shortcut }

    var body: some View {
        LabeledContent {
            Button {
                model.send(.record(!shortcut.recording))
            } label: {
                Text(shortcut.recording ? "Type a shortcut" : Format.keys(shortcut.keys))
                    .font(.title3)
                    .foregroundStyle(shortcut.recording ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.primary))
                    .contentTransition(.opacity)
                    .frame(minWidth: 116)
                    .padding(.vertical, 2)
            }
            .buttonStyle(.glass)
            .animation(.smooth(duration: 0.2), value: shortcut.recording)
        } label: {
            Text("Start or stop listening")
            Text(note)
        }
    }

    private var note: String {
        if let error = shortcut.error { return error }
        if shortcut.recording { return "Hold ⌘, ⌃, ⌥ or ⇧ and press a key. Esc cancels." }
        if shortcut.taken { return "Another app uses this shortcut. Click it to choose a new one." }
        return "Works in every app. Click it to choose a new one."
    }
}

struct ModelPane: View {
    let model: WindowModel
    @State private var custom = ""

    private var choice: ModelChoice { model.state.model }
    private var known: Bool { choice.models.contains { $0.id == choice.id } }

    var body: some View {
        Section {
            Picker("Model", selection: Binding(get: { choice.id }, set: { model.send(.model($0)) })) {
                ForEach(choice.models) { Text($0.name).tag($0.id) }
                if !known { Text(choice.name).tag(choice.id) }
            }
            if !choice.efforts.isEmpty {
                Picker(selection: Binding(get: { choice.effort }, set: { model.send(.effort($0)) })) {
                    ForEach(choice.efforts) { Text($0.name).tag($0.id) }
                } label: {
                    Text("Effort")
                    Text("Lower is faster. Higher thinks longer before it acts.")
                }
                .pickerStyle(.segmented)
            }
        } footer: {
            Text("Runs on your Claude plan through Claude Code.")
        }
        Section {
            LabeledContent {
                TextField("Model ID", text: $custom, prompt: Text(choice.id))
                    .labelsHidden()
                    .onSubmit {
                        model.send(.model(custom))
                        custom = ""
                    }
            } label: {
                Text("Another model")
                Text("Type its ID and press Return.")
            }
            LabeledContent("Model list") {
                Button(choice.refreshing ? "Refreshing…" : "Refresh") { model.send(.refreshModels) }
                    .disabled(choice.refreshing)
            }
        }
    }
}

struct PermissionsPane: View {
    let model: WindowModel

    var body: some View {
        Section {
            ForEach(model.state.permissions) { PermissionRow(permission: $0) { model.send(.permission($0)) } }
        } header: {
            Text("macOS Permissions")
        } footer: {
            Text(model.state.permissions.allSatisfy { $0.allowed == true }
                ? "Everything Titan needs is allowed."
                : "Turn on Titan in each list. Reopen the app if a change does not show here.")
        }
        Section("Approval") {
            Setting("Ask before sending, posting or deleting",
                    "Shows a question you answer with a click, or by saying yes or no. When this is off, Titan does these things without asking.",
                    model.toggle(.askFirst))
        }
    }
}

struct PermissionRow: View {
    let permission: Permission
    let open: (String) -> Void

    var body: some View {
        LabeledContent {
            switch permission.allowed {
            case true?:
                Label("Allowed", systemImage: "checkmark.circle.fill")
                    .symbolRenderingMode(.multicolor).foregroundStyle(.secondary)
            case false?: Button("Open Settings…") { open(permission.page) }
            case nil: Text("macOS will ask").foregroundStyle(.secondary)
            }
        } label: {
            Label {
                Text(permission.name)
                Text(permission.purpose)
            } icon: {
                Image(systemName: symbol).symbolRenderingMode(.hierarchical).foregroundStyle(.tint)
            }
        }
        .animation(.smooth(duration: 0.3), value: permission.allowed)
    }

    private var symbol: String {
        switch permission.page {
        case "Privacy_Accessibility": "accessibility"
        case "Privacy_ScreenCapture": "rectangle.dashed.badge.record"
        default: "mic"
        }
    }
}

struct AccountPane: View {
    let model: WindowModel
    @State private var name = ""
    @State private var adding = false
    @State private var asksRemove = false
    @State private var asksSignOut = false

    private var claude: ClaudeStatus { model.state.claude }
    private var selected: Account? { model.state.accounts.first(where: \.selected) }

    var body: some View {
        Section {
            LabeledContent {
                if let connect = claude.connect {
                    Button(connect) { model.send(.signIn) }.disabled(claude.busy)
                } else if claude.canSignOut {
                    Button("Sign Out…") { asksSignOut = true }.disabled(claude.busy)
                }
            } label: {
                Text(claude.status)
                Text(claude.help)
            }
            if let email = claude.email { LabeledContent("Account", value: email) }
            if let use = claude.planUse { LabeledContent("Plan use", value: use) }
        } header: {
            Text("Claude")
        }
        Section {
            if model.state.accounts.count > 1 {
                Picker("Use", selection: Binding(get: { selected?.id }, set: { model.send(.account($0)) })) {
                    ForEach(model.state.accounts) { Text($0.name).tag($0.id) }
                }
                .disabled(claude.busy)
            }
            HStack {
                Spacer()
                if selected?.id != nil {
                    Button("Remove…", role: .destructive) { asksRemove = true }.disabled(claude.busy)
                }
                Button("Add Account…") { adding = true }.disabled(claude.busy)
            }
        } header: {
            Text("Accounts")
        } footer: {
            Text("Each added account signs in on its own. The one in Claude Code stays as it is.")
        }
        .alert("Add an account", isPresented: $adding) {
            TextField("Name", text: $name, prompt: Text("Work"))
            Button("Add") {
                model.send(.addAccount(name))
                name = ""
            }
            Button("Cancel", role: .cancel) { name = "" }
        } message: {
            Text("Give it a name. You sign in with Claude Code after that.")
        }
        .alert("Remove “\(selected?.name ?? "")”?", isPresented: $asksRemove) {
            Button("Remove", role: .destructive) { model.send(.removeAccount) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Sign out first to end its access. Files that Claude Code saved for it stay on this Mac.")
        }
        .alert("Sign out of “\(selected?.name ?? "")”?", isPresented: $asksSignOut) {
            Button("Sign Out", role: .destructive) { model.send(.signOut) }
            Button("Cancel", role: .cancel) {}
        }
    }
}

struct AdvancedPane: View {
    let model: WindowModel

    var body: some View {
        Section("Tasks") {
            Setting("Start while I type", "Begins after three words and follows along as you go on.", model.toggle(.liveTyping))
            Setting("Act as the reply arrives", "Does each step as soon as it is known instead of waiting for the whole plan.",
                    model.toggle(.streamActions))
            Setting("Follow screen changes", "Watches for changes during a task.", model.toggle(.followScreen))
            Setting("Number things in screenshots", "Helps fast models click the right thing.", model.toggle(.numberedBadges))
        }
        Section("Pointer") {
            Setting("Never move my pointer", "Says so when something can only be done with it.", model.toggle(.pointerIndependent))
        }
        Section {
            Setting("Watch the connection", "Tells a weak connection apart from a slow model.", model.toggle(.networkHealth))
            LabeledContent(model.state.networkHealth.text ?? "Not checked yet") {
                Button(model.state.networkHealth.checking ? "Checking…" : "Check Now") { model.send(.checkNetwork) }
                    .disabled(model.state.networkHealth.checking)
            }
        } header: {
            Text("Network")
        } footer: {
            Text("Titan \(model.state.version), private build. It never looks for or installs updates.")
        }
    }
}
