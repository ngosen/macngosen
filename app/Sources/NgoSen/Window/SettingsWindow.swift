import AppKit
import CField
import SwiftUI
import UniformTypeIdentifiers

/// Enamel, the one colour of Ngó Sen's own: darker on light surfaces, the lighter step on dark
/// ones, where the dark one cannot be told from the grey behind it.
let enamel = Color(nsColor: NSColor(name: nil) { look in
    look.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        ? NSColor(srgbRed: 0x6f / 255, green: 0xcb / 255, blue: 0xb8 / 255, alpha: 1)
        : NSColor(srgbRed: 0x1c / 255, green: 0x6b / 255, blue: 0x5f / 255, alpha: 1)
})

/// The page about Ngó Sen: the one page that is not rows of settings.
let aboutTitle = "Giới thiệu"
let appsTitle = "Theo từng app"
let backupTitle = "Sao lưu"
let checkTitle = "Kiểm tra máy"

/// Each page's symbol, by its title; the titles come from Rust.
func icon(of page: String) -> String {
    switch page {
    case "Gõ chữ": return "keyboard"
    case "Gõ nhanh": return "bolt"
    case "Nâng cao": return "slider.horizontal.3"
    case "Theo từng app": return "square.grid.2x2"
    case "Chuyển mã": return "arrow.left.arrow.right"
    case "Sao lưu": return "externaldrive"
    case "Kiểm tra máy": return "stethoscope"
    default: return "info.circle"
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

/// A page of settings, drawn from what Rust says is on it.
struct RowsPage: View {
    @EnvironmentObject private var store: SettingsStore
    let page: PageSpec
    @State private var tried = ""

    var body: some View {
        Form {
            ForEach(page.sections) { section in
                Section {
                    ForEach(section.items) { item in row(item) }
                } header: {
                    if !section.title.isEmpty { Text(section.title) }
                }
            }
        }
        .formStyle(.grouped)
    }

    @ViewBuilder private func row(_ item: PageItem) -> some View {
        let label = item.label ?? ""
        switch item.kind {
        case "choice":
            SettingRow(title: label, help: item.help ?? "", example: item.example ?? "") {
                Picker(label, selection: store.choice(item)) {
                    ForEach(Array(zip(item.values ?? [], item.choices ?? [])), id: \.0) { value, name in Text(name).tag(value) }
                }
                // A long choice does not push the help off the row.
                .labelsHidden().frame(maxWidth: 260, alignment: .trailing).fixedSize()
            }
            .disabled(item.enabled == false)
        case "toggle":
            SettingRow(title: label, help: item.help ?? "", example: item.example ?? "") {
                Toggle(label, isOn: store.toggle(item)).labelsHidden().toggleStyle(.switch)
            }
            .disabled(item.enabled == false)
        case "macros":
            MacrosSection()
        case "chat":
            ChatList()
        case "mine":
            MineList()
        case "learned":
            LearnedList()
        case "convert":
            ConvertFields()
        case "try":
            VStack(alignment: .leading, spacing: 6) {
                Text(item.help ?? "").font(.callout).foregroundStyle(.secondary)
                TextField(label, text: $tried, prompt: Text("Gõ thử ở đây"))
                    .labelsHidden().font(.system(size: 17)).textFieldStyle(.roundedBorder)
            }
            .padding(.vertical, 4)
        default:
            Text(item.text ?? "").font(.callout).foregroundStyle(.secondary)
        }
    }
}

/// The text to convert and its result, which follows every change of the text or the settings.
struct ConvertFields: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var source = ""
    @State private var result = ""
    @State private var status = ""
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 12) {
                box("Chữ cần chuyển", text: $source)
                // Read only, and still selectable.
                box("Kết quả", text: .constant(result))
            }
            HStack {
                Button("Dán") { source = NSPasteboard.general.string(forType: .string) ?? source }
                Button("Xoá") { source = "" }.disabled(source.isEmpty)
                Spacer()
                Text(copied ? "Đã chép." : status).font(.callout).foregroundStyle(.secondary)
                Button("Chép kết quả") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(result, forType: .string)
                    copied = true
                }
                .buttonStyle(.borderedProminent).disabled(result.isEmpty)
            }
        }
        .padding(.vertical, 4)
        .onAppear(perform: convert)
        .onChange(of: source) { _ in convert() }
        .onChange(of: store.stamp) { _ in convert() }
    }

    private func box(_ title: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.callout).foregroundStyle(.secondary)
            TextEditor(text: text)
                .font(.body).frame(minHeight: 140)
                .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(.quaternary))
                .accessibilityLabel(title)
        }
    }

    private func convert() {
        copied = false
        guard let raw = mnf_convert(Stored.lines(), source) else { return }
        defer { mnf_string_free(raw) }
        let all = String(cString: raw)
        let cut = all.firstIndex(of: "\n") ?? all.endIndex
        status = String(all[..<cut])
        result = cut == all.endIndex ? "" : String(all[all.index(after: cut)...])
    }
}

/// What Ngó Sen needs on this Mac, checked, and what to send with a fault.
struct CheckPage: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var checks = SettingsStore.Checks()

    var body: some View {
        Form {
            Section {
                SettingRow(title: checks.title, help: checks.help) {
                    Button("Kiểm tra lại") { checks = store.checks() }
                }
            }
            Section {
                ForEach(checks.checks) { check in
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        // A shape of its own per state, and its name for VoiceOver: never colour alone.
                        Image(systemName: Self.symbol(check.kind))
                            .foregroundStyle(check.kind == "fix" ? Color.orange : check.kind == "ok" ? enamel : Color.secondary)
                            .accessibilityLabel(Self.state(check.kind))
                            .frame(width: 18)
                        VStack(alignment: .leading, spacing: 3) {
                            Text(check.title)
                            Text(check.detail).font(.callout).foregroundStyle(.secondary)
                                .fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
                        }
                    }
                    .padding(.vertical, 4)
                    .accessibilityElement(children: .combine)
                }
            }
            Section("Gửi lỗi") {
                SettingRow(
                    title: "Lưu nhật ký gõ",
                    help: "Bấm ngay sau khi gõ bị lỗi, rồi gửi tệp đó. Tệp ghi việc bộ gõ làm trong 15 phút vừa qua kèm thông tin máy, không có chữ đã gõ."
                ) {
                    Button("Lưu nhật ký gõ…", action: saveLog)
                }
                SettingRow(
                    title: "Thông tin máy",
                    help: "Phiên bản macOS và Ngó Sen, các cài đặt và kết quả kiểm tra ở trên. Không có chữ đã gõ, không có nội dung gõ tắt."
                ) {
                    Button("Chép thông tin máy") { store.copyMachineInfo() }.buttonStyle(.borderedProminent)
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { checks = store.checks() }
    }

    private static func symbol(_ kind: String) -> String {
        kind == "ok" ? "checkmark.circle.fill" : kind == "fix" ? "exclamationmark.triangle.fill" : "info.circle"
    }

    private static func state(_ kind: String) -> String {
        kind == "ok" ? "Ổn" : kind == "fix" ? "Cần sửa" : "Lưu ý"
    }

    private func saveLog() {
        let panel = NSSavePanel()
        panel.title = "Lưu nhật ký gõ"
        panel.nameFieldStringValue = "ngosen-nhat-ky.txt"
        guard panel.runModal() == .OK, let file = panel.url else { return }
        store.saveLog(to: file)
    }
}

/// Everything stored, out to a file and back from one.
struct BackupPage: View {
    @EnvironmentObject private var store: SettingsStore

    var body: some View {
        Form {
            Section {
                SettingRow(
                    title: "Sao lưu ra tệp",
                    help: "Mọi cài đặt, cài đặt theo từng app, bảng gõ tắt, Chữ của tôi và chữ viết tắt để nguyên. "
                        + "Ai có tệp cũng đọc được: đừng đưa người khác nếu gõ tắt có địa chỉ hay số tài khoản."
                ) {
                    Button("Sao lưu…", action: save).buttonStyle(.borderedProminent)
                }
                SettingRow(
                    title: "Khôi phục từ tệp",
                    help: "Cài đặt và các bảng trong tệp thay cho những gì đang dùng; dùng ngay, hoàn tác được. "
                        + "Nhận cả tệp của Ngó Sen trên Windows và Linux."
                ) {
                    Button("Khôi phục…", action: open)
                }
            }
        }
        .formStyle(.grouped)
    }

    private func save() {
        let panel = NSSavePanel()
        let stamp = DateFormatter()
        stamp.dateFormat = "yyyyMMdd-HHmmss"
        panel.title = "Sao lưu ra tệp"
        panel.nameFieldStringValue = "ngosen-backup-\(stamp.string(from: Date())).json"
        panel.allowedContentTypes = [.json]
        if panel.runModal() == .OK, let file = panel.url { store.backup(to: file) }
    }

    private func open() {
        let panel = NSOpenPanel()
        panel.title = "Khôi phục từ tệp"
        panel.allowedContentTypes = [.json]
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let file = panel.url { store.restore(from: file) }
    }
}

struct AboutPage: View {
    @EnvironmentObject private var store: SettingsStore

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
            if let version = store.newer {
                Section {
                    SettingRow(title: "Đã có Ngó Sen \(version)", help: "Cài đè lên bản đang dùng, cài đặt của bạn vẫn giữ nguyên.") {
                        Button("Tải về") { if let page = UpdateCheck.page(of: version) { NSWorkspace.shared.open(page) } }
                            .buttonStyle(.borderedProminent)
                    }
                }
            }
            Section {
                SettingRow(title: "Website", help: "ngosen.github.io: hướng dẫn và bản mới.") {
                    Button("Mở website") { open("https://ngosen.github.io") }
                }
                SettingRow(title: "Báo khi có bản mới", help: updateHelp) {
                    Toggle("Báo khi có bản mới", isOn: Binding(get: { store.tellsNewer }, set: { store.tellNewer($0) }))
                        .labelsHidden().toggleStyle(.switch)
                }
                SettingRow(title: "Báo lỗi hoặc góp ý", help: "Báo trên GitHub để lỗi được tìm và sửa.") {
                    Button("Báo lỗi trên GitHub") { open("https://github.com/ngosen/macngosen/issues") }
                }
            }
            Section("Ghi công") {
                Text("Lõi gõ ngosen-bamboo của Ngó Sen trên Linux (LGPL-2.1), dựa trên bamboo-core (MIT).")
                Text("Danh sách từ tiếng Anh: Moby Words (phạm vi công cộng), Wikipedia và các dự án cùng nhà (CC BY-SA 4.0).")
                Text("Bảng đoán dấu Tim Sen và danh sách chính tả: Wikipedia tiếng Việt (CC BY-SA 4.0), FineWeb-2 (ODC-By 1.0).")
                Text("Ngó Sen phát hành theo giấy phép GNU GPL phiên bản 3.")
            }
        }
        .formStyle(.grouped)
    }

    private let updateHelp =
        "Mỗi ngày Ngó Sen hỏi GitHub một lần xem có bản mới không. GitHub chỉ thấy địa chỉ IP, như khi bạn mở trang đó bằng trình duyệt. Không gửi chữ bạn gõ."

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
            Text(saved.text)
            Spacer()
            if saved.undoes {
                Button("Hoàn tác") { store.undo() }.keyboardShortcut("z", modifiers: .command)
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(enamel.opacity(0.5)))
        .padding(.horizontal, 20).padding(.bottom, 14)
        .task(id: saved.serial) {
            guard let stays = saved.stays else { return }
            try? await Task.sleep(nanoseconds: UInt64(stays * 1_000_000_000))
            if !Task.isCancelled { store.dismiss(saved.serial) }
        }
        .accessibilityElement(children: .contain)
    }
}

struct SettingsView: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var page: String? = "Gõ chữ"

    /// In the order of the Windows window: the apps come before the conversion.
    private var titles: [String] {
        var all = store.pages.map(\.title)
        all.insert(appsTitle, at: all.firstIndex(of: "Chuyển mã") ?? all.endIndex)
        return all + [backupTitle, checkTitle, aboutTitle]
    }

    var body: some View {
        NavigationSplitView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 10) {
                    Logo(size: 32)
                    Text("Ngó Sen").font(.system(size: 20))
                }
                .padding(.horizontal, 18).padding(.top, 6).padding(.bottom, 10)
                List(titles, id: \.self, selection: $page) { title in
                    Label {
                        Text(title)
                    } icon: {
                        // The accent marks the page in use only.
                        Image(systemName: icon(of: title)).foregroundStyle(page == title ? enamel : Color.secondary)
                    }
                    .tag(title)
                }
            }
            .navigationSplitViewColumnWidth(210)
        } detail: {
            Group {
                if let spec = store.pages.first(where: { $0.title == page }) {
                    RowsPage(page: spec)
                } else if page == appsTitle {
                    AppsPage()
                } else if page == backupTitle {
                    BackupPage()
                } else if page == checkTitle {
                    CheckPage()
                } else {
                    AboutPage()
                }
            }
            .navigationTitle(page ?? aboutTitle)
            .safeAreaInset(edge: .bottom) {
                if let saved = store.saved { SavedBar(saved: saved) }
            }
        }
        .tint(enamel)
        .frame(minWidth: 640, minHeight: 480)
    }
}

/// The settings window: this executable run from the helper bundle inside the input method's.
enum SettingsWindow {
    /// What the helper's bundle identifier adds to the input method's.
    static let suffix = ".settings"
    private static var window: NSWindow?
    private static let delegate = Delegate()

    private final class Delegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
        func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
        // Opened again while it runs: macOS starts no second one, the window comes forward.
        func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
            SettingsWindow.window?.makeKeyAndOrderFront(nil)
            return false
        }
    }

    /// Without a menu that names them, Command+A, C, V, X and Z do nothing in the text fields.
    private static func menu() -> NSMenu {
        let main = NSMenu()
        let own = NSMenu()
        own.addItem(withTitle: "Đóng cửa sổ", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        own.addItem(withTitle: "Thoát Cài đặt Ngó Sen", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let edit = NSMenu(title: "Sửa")
        edit.addItem(withTitle: "Hoàn tác", action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(withTitle: "Làm lại", action: Selector(("redo:")), keyEquivalent: "Z")
        edit.addItem(.separator())
        edit.addItem(withTitle: "Cắt", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "Chép", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "Dán", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "Chọn tất cả", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        for sub in [own, edit] {
            let item = NSMenuItem()
            item.submenu = sub
            main.addItem(item)
        }
        return main
    }

    static func run() -> Never {
        let app = NSApplication.shared
        app.delegate = delegate
        app.mainMenu = menu()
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
        window.makeKeyAndOrderFront(nil)
        app.activate(ignoringOtherApps: true)
        app.run()
        exit(0)
    }

    /// Opens the window from the input method, or brings the open one forward.
    static func open() {
        let helper = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/NgoSenSettings.app")
        let how = NSWorkspace.OpenConfiguration()
        how.activates = true
        NSWorkspace.shared.openApplication(at: helper, configuration: how)
    }
}
