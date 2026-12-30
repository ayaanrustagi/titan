// What the window shows and what the user can do in it. No drawing here.
// Field names match companion/native_state.rs, and `Action` matches the enum in companion/native.rs.
import Foundation

struct WindowState: Decodable, Equatable {
    var version = ""
    /// The welcome page to show, or nil once setup is done.
    var setup: Int?
    var running = false
    var status = ""
    var thinking = ""
    var hearing = ""
    var toast: Toast?
    var starting: String?
    var network: Notice?
    var lens: String?
    var runs: [RunRow] = []
    var run: RunPage?
    var details = false
    var shortcut = Shortcut()
    var model = ModelChoice()
    var claude = ClaudeStatus()
    var accounts: [Account] = []
    var voice = VoiceStatus()
    var permissions: [Permission] = []
    var switches: [String: Bool] = [:]
    var detailedNotch = false
    var networkHealth = NetworkHealth()
}

struct Notice: Decodable, Equatable {
    var title = ""
    var text = ""
}

/// The number tells the same words said twice apart.
struct Toast: Decodable, Equatable {
    var id = 0
    var text = ""
}

struct RunRow: Decodable, Equatable, Identifiable {
    var id = ""
    var goal = ""
    /// Milliseconds since 1970.
    var started: Double = 0
    var ms: Double?
    var success: Bool?
    var commands = 0
    var model = ""

    var date: Date { Date(timeIntervalSince1970: started / 1000) }
    var running: Bool { success == nil }
}

struct RunPage: Decodable, Equatable {
    var id = ""
    var goal = ""
    var started: Double = 0
    var ms: Double?
    var success: Bool?
    var commands = 0
    var model = ""
    var events: [Event] = []
}

/// One line of a task. The summary leaves the fields after `ms` out.
struct Event: Decodable, Equatable, Identifiable {
    var id = ""
    var role = ""
    var text = ""
    var tool: String?
    var ms: Double?
    var code: Bool?
    var step: Int?
    var title: String?
    var arguments: String?
    var at: Double?
}

struct Shortcut: Decodable, Equatable {
    var keys: [String] = []
    var recording = false
    var error: String?
    /// Another app has it, so pressing it does nothing here.
    var taken = false
}

struct Choice: Decodable, Equatable, Identifiable {
    var id = ""
    var name = ""
    var about: String?
}

struct ModelChoice: Decodable, Equatable {
    var id = ""
    var name = ""
    var effort = ""
    var models: [Choice] = []
    var efforts: [Choice] = []
    var refreshing = false
}

struct ClaudeStatus: Decodable, Equatable {
    var status = ""
    var help = ""
    var installed = false
    var signedIn: Bool?
    var email: String?
    var planUse: String?
    /// What the connect button says. Nil when there is nothing to connect.
    var connect: String?
    /// Terminal is open for the install or the sign-in.
    var connecting = false
    var busy = false
    var canSignOut = false

    var ready: Bool { installed && signedIn == true }
}

struct Account: Decodable, Equatable, Identifiable {
    /// Nil is the sign-in that belongs to Claude Code itself.
    var id: String?
    var name = ""
    var selected = false
}

struct SpeechModel: Decodable, Equatable {
    var name = ""
    var languages = ""
}

struct VoiceStatus: Decodable, Equatable {
    var ready = false
    var listening = false
    var microphone = ""
    var error: String?
    var engine = ""
    var checking = false
    var model: Int?
    var models: [SpeechModel] = []
    var installed = false
    /// Percent of the download that is done.
    var installing: Int?
    var installError: String?
    var size = 0
    /// Megabytes for the model that knows more languages, when it is worth offering.
    var moreLanguages: Int?
    var inputs: [String] = []
    var input: String?
    var idleSeconds = 300
    var choosesVietnamese = false

    var offer: String {
        "\(chosen.name) understands \(chosen.languages). Your voice never leaves this Mac. \(size) MB."
    }

    var chosen: SpeechModel { model.flatMap { models.indices.contains($0) ? models[$0] : nil } ?? SpeechModel() }
}

struct Permission: Decodable, Equatable, Identifiable {
    var name = ""
    var purpose = ""
    var page = ""
    /// Nil until macOS has asked.
    var allowed: Bool?
    var id: String { page }
}

struct NetworkHealth: Decodable, Equatable {
    var checking = false
    var text: String?
}

enum Switch: String {
    case floatingNotch, hideNotch, answersOnScreen, closeToMenuBar, startAtLogin, liveTyping
    case agentCursor, followScreen, streamActions, pointerIndependent, numberedBadges
    case askFirst, networkHealth, contextCorrection, listenOnStartup, speakAnswers, vietnamese
}

enum Action {
    case draft(String), submit(String), voice, stop
    case selectRun(String), newTask, details(Bool), copyRun(String, json: Bool), copyEvent(String)
    case clearMemory, clearLens
    case model(String), effort(String), refreshModels
    case account(String?), addAccount(String), removeAccount, signIn, signOut, lookForClaude
    case speechModel(Int), installVoice, microphone(String?), refreshMicrophones, microphoneModes, idleUnload(Int)
    case toggle(Switch, Bool), notchStyle(detailed: Bool), checkNetwork
    case record(Bool), shortcut(key: String, cmd: Bool, ctrl: Bool, alt: Bool, shift: Bool)
    case permission(String), setup(Int), finishSetup, refresh, open, close

    /// The name first, then the fields.
    private var fields: (String, [String: Any?]) {
        switch self {
        case .draft(let text): ("draft", ["text": text])
        case .submit(let text): ("submit", ["text": text])
        case .voice: ("voice", [:])
        case .stop: ("stop", [:])
        case .selectRun(let id): ("selectRun", ["id": id])
        case .newTask: ("newTask", [:])
        case .details(let on): ("details", ["on": on])
        case .copyRun(let id, let json): ("copyRun", ["id": id, "json": json])
        case .copyEvent(let id): ("copyEvent", ["id": id])
        case .clearMemory: ("clearMemory", [:])
        case .clearLens: ("clearLens", [:])
        case .model(let id): ("model", ["id": id])
        case .effort(let id): ("effort", ["id": id])
        case .refreshModels: ("refreshModels", [:])
        case .account(let id): ("account", ["id": id])
        case .addAccount(let name): ("addAccount", ["name": name])
        case .removeAccount: ("removeAccount", [:])
        case .signIn: ("signIn", [:])
        case .signOut: ("signOut", [:])
        case .lookForClaude: ("lookForClaude", [:])
        case .speechModel(let index): ("speechModel", ["index": index])
        case .installVoice: ("installVoice", [:])
        case .microphone(let name): ("microphone", ["name": name])
        case .refreshMicrophones: ("refreshMicrophones", [:])
        case .microphoneModes: ("microphoneModes", [:])
        case .idleUnload(let seconds): ("idleUnload", ["seconds": seconds])
        case .toggle(let name, let on): ("switch", ["name": name.rawValue, "on": on])
        case .notchStyle(let detailed): ("notchStyle", ["detailed": detailed])
        case .checkNetwork: ("checkNetwork", [:])
        case .record(let on): ("record", ["on": on])
        case .shortcut(let key, let cmd, let ctrl, let alt, let shift):
            ("shortcut", ["key": key, "cmd": cmd, "ctrl": ctrl, "alt": alt, "shift": shift])
        case .permission(let page): ("permission", ["page": page])
        case .setup(let page): ("setup", ["page": page])
        case .finishSetup: ("finishSetup", [:])
        case .refresh: ("refresh", [:])
        case .open: ("open", [:])
        case .close: ("close", [:])
        }
    }

    var json: String {
        let (name, values) = fields
        let object = values.compactMapValues { $0 }.merging(["do": name]) { value, _ in value }
        guard let data = try? JSONSerialization.data(withJSONObject: object) else { return "{}" }
        return String(decoding: data, as: UTF8.self)
    }
}
