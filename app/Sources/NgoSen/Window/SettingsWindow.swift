import AppKit
import SwiftUI

/// Enamel, the one colour of Ngó Sen's own: darker on light surfaces, the lighter step on dark
/// ones, where the dark one cannot be told from the grey behind it.
let enamel = Color(nsColor: NSColor(name: nil) { look in
    look.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        ? NSColor(srgbRed: 0x6f / 255, green: 0xcb / 255, blue: 0xb8 / 255, alpha: 1)
        : NSColor(srgbRed: 0x1c / 255, green: 0x6b / 255, blue: 0x5f / 255, alpha: 1)
})

/// The pages that exist so far, in the order the Linux and Windows windows have them.
enum Page: String, CaseIterable, Identifiable {
    case typing = "Gõ chữ"
    case about = "Giới thiệu"

    var id: String { rawValue }
    var icon: String {
        switch self {
        case .typing: return "keyboard"
        case .about: return "info.circle"
        }
    }
}

/// A setting's name, a line of help, keys and what they type, and its control on the right.
struct SettingRow<Control: View>: View {
    let title: String
    var help = ""
    var example = ""
    @ViewBuilder var control: Control

    var body: some View {
        HStack(alignment: .center, spacing: 16) {
            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                if !help.isEmpty {
                    Text(help).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                // Never larger than the setting it explains.
                if !example.isEmpty { Text(example).padding(.top, 2).textSelection(.enabled) }
            }
            Spacer(minLength: 12)
            control
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
    }
}

struct TypingPage: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var tried = ""

    var body: some View {
        Form {
            Section {
                if let method = store.specs["InputMethod"] {
                    SettingRow(title: method.label, example: example(of: method)) {
                        Picker(method.label, selection: store.choice(method.name)) {
                            ForEach(Array(zip(method.values, method.choices)), id: \.0) { value, name in Text(name).tag(value) }
                        }
                        .labelsHidden().fixedSize()
                    }
                }
            }
            Section("Gõ thử") {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Ô này gõ bằng chính Ngó Sen đang chạy, với cài đặt đang chọn.")
                        .font(.callout).foregroundStyle(.secondary)
                    TextField("Gõ thử", text: $tried, prompt: Text("Gõ thử ở đây"))
                        .labelsHidden().font(.system(size: 17)).textFieldStyle(.roundedBorder)
                }
                .padding(.vertical, 4)
            }
        }
        .formStyle(.grouped)
    }

    private func example(of spec: SettingSpec) -> String {
        guard let at = spec.values.firstIndex(of: store.value(spec.name)), spec.examples.indices.contains(at) else { return "" }
        return spec.examples[at]
    }
}

struct AboutPage: View {
    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    var body: some View {
        Form {
            Section {
                HStack(spacing: 16) {
                    Logo(size: 64)
                    VStack(alignment: .leading, spacing: 3) {
                        Text("Ngó Sen").font(.system(size: 22))
                        Text("Phiên bản \(version)").foregroundStyle(.secondary)
                        Text("Bộ gõ tiếng Việt cho macOS.").foregroundStyle(.secondary)
                    }
                }
                .padding(.vertical, 6)
            }
            Section {
                SettingRow(title: "Website", help: "ngosen.github.io: hướng dẫn và bản mới.") {
                    Button("Mở website") { open("https://ngosen.github.io") }
                }
                SettingRow(title: "Báo lỗi hoặc góp ý", help: "Báo trên GitHub để lỗi được tìm và sửa.") {
                    Button("Báo lỗi trên GitHub") { open("https://github.com/ngosen/macngosen/issues") }
                }
            }
            Section("Ghi công") {
                Text("Lõi gõ ngosen-bamboo của Ngó Sen trên Linux (LGPL-2.1), dựa trên bamboo-core (MIT).")
                Text("Ngó Sen phát hành theo giấy phép GNU GPL phiên bản 3.")
            }
        }
        .formStyle(.grouped)
    }

    private func open(_ address: String) {
        if let url = URL(string: address) { NSWorkspace.shared.open(url) }
    }
}

/// The mark of Ngó Sen, from the bundle. Decoration beside the name: not read out.
struct Logo: View {
    let size: CGFloat
    var body: some View {
        if let url = Bundle.main.url(forResource: "Logo", withExtension: "png"), let image = NSImage(contentsOf: url) {
            Image(nsImage: image).resizable().interpolation(.high).frame(width: size, height: size).accessibilityHidden(true)
        }
    }
}

/// "Đã lưu …" with Undo, as on Linux and Windows: it leaves after five seconds.
struct SavedBar: View {
    @EnvironmentObject private var store: SettingsStore
    let saved: SettingsStore.Saved

    var body: some View {
        HStack {
            Text("Đã lưu “\(saved.label)”.")
            Spacer()
            Button("Hoàn tác") { store.undo() }.keyboardShortcut("z", modifiers: .command)
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(enamel.opacity(0.5)))
        .padding(.horizontal, 20).padding(.bottom, 14)
        .task(id: saved.serial) {
            try? await Task.sleep(nanoseconds: 5_000_000_000)
            store.dismiss(saved.serial)
        }
        .accessibilityElement(children: .contain)
    }
}

struct SettingsView: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var page: Page? = .typing

    var body: some View {
        NavigationSplitView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 10) {
                    Logo(size: 32)
                    Text("Ngó Sen").font(.system(size: 20))
                }
                .padding(.horizontal, 18).padding(.top, 6).padding(.bottom, 10)
                List(Page.allCases, selection: $page) { item in
                    Label {
                        Text(item.rawValue)
                    } icon: {
                        // The accent marks the page in use only.
                        Image(systemName: item.icon).foregroundStyle(page == item ? enamel : Color.secondary)
                    }
                    .tag(item)
                }
            }
            .navigationSplitViewColumnWidth(210)
        } detail: {
            Group {
                switch page ?? .typing {
                case .typing: TypingPage()
                case .about: AboutPage()
                }
            }
            .navigationTitle((page ?? .typing).rawValue)
            .safeAreaInset(edge: .bottom) {
                if let saved = store.saved { SavedBar(saved: saved) }
            }
        }
        .tint(enamel)
        .frame(minWidth: 640, minHeight: 480)
    }
}

/// Runs the settings window as a process of its own, started with `--settings`.
enum SettingsWindow {
    private static let show = Notification.Name("io.github.ngosen.inputmethod.settings.show")
    private static var window: NSWindow?
    private static var lock: Int32 = -1

    /// Whether this process is the only settings window. One that is not asks the other to come
    /// to the front.
    private static func alone() -> Bool {
        let folder = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent(Bundle.main.bundleIdentifier ?? "NgoSen")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        lock = Darwin.open(folder.appendingPathComponent("settings.lock").path, O_CREAT | O_RDWR, 0o600)
        guard lock >= 0, flock(lock, LOCK_EX | LOCK_NB) == 0 else {
            DistributedNotificationCenter.default().postNotificationName(show, object: nil, userInfo: nil, deliverImmediately: true)
            return false
        }
        return true
    }

    static func run() -> Never {
        guard alone() else { exit(0) }
        let app = NSApplication.shared
        // No Dock icon: the window belongs to the input method.
        app.setActivationPolicy(.accessory)
        let store = SettingsStore()
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 860, height: 560),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.title = "Ngó Sen – Cài đặt"
        window.contentView = NSHostingView(rootView: SettingsView().environmentObject(store))
        window.isReleasedWhenClosed = false
        window.center()
        window.setFrameAutosaveName("NgoSenSettings")
        self.window = window
        let front = {
            window.makeKeyAndOrderFront(nil)
            app.activate(ignoringOtherApps: true)
        }
        DistributedNotificationCenter.default().addObserver(forName: show, object: nil, queue: .main) { _ in front() }
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: window, queue: .main) { _ in exit(0) }
        front()
        app.run()
        exit(0)
    }

    /// Opens the window from the input method: a second process of this executable.
    static func open() {
        guard let executable = Bundle.main.executableURL else { return }
        let process = Process()
        process.executableURL = executable
        process.arguments = ["--settings"]
        try? process.run()
    }
}
