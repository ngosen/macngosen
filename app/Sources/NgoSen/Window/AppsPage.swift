import AppKit
import SwiftUI

/// The applications that type by settings of their own.
struct AppsPage: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var open: String?

    private static let methods = ["", "Telex", "VNI", "Telex + VNI"]
    private static let charsets = ["", "Unicode", "TCVN3 (ABC)", "VNI Windows"]

    var body: some View {
        Form {
            Section {
                Text("App không có ở đây gõ như chung. Đổi là có tác dụng ngay, không cần mở lại app.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            Section {
                if store.rules.isEmpty {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Chưa có app nào. Đặt riêng khi một app cần gõ khác đi, ví dụ tắt tiếng Việt trong game.")
                        Text("Mở app đó lên trước, rồi bấm “Thêm app…”.")
                    }
                    .font(.callout).foregroundStyle(.secondary).padding(.vertical, 4)
                }
                ForEach(store.rules) { rule in
                    DisclosureGroup(isExpanded: Binding(get: { open == rule.app }, set: { open = $0 ? rule.app : nil })) {
                        settings(of: rule)
                    } label: {
                        HStack(spacing: 10) {
                            AppIcon(bundle: rule.app)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(rule.name)
                                Text(rule.summary).font(.callout).foregroundStyle(.secondary)
                            }
                        }
                        .padding(.vertical, 2)
                        .accessibilityElement(children: .combine)
                    }
                }
            } header: {
                HStack {
                    Text("App đặt riêng")
                    Spacer()
                    addMenu
                }
            }
        }
        .formStyle(.grouped)
    }

    @ViewBuilder private func settings(of rule: Stored.Rule) -> some View {
        SettingRow(title: "Tiếng Việt") {
            Picker("Tiếng Việt", selection: Binding(get: { rule.off }, set: { store.setRule(of: rule.app, name: rule.name, off: $0) })) {
                Text("Như chung").tag(false)
                Text("Luôn tắt").tag(true)
            }
            .labelsHidden().fixedSize()
        }
        SettingRow(title: "Kiểu gõ") {
            Picker("Kiểu gõ", selection: Binding(get: { rule.method }, set: { store.setRule(of: rule.app, name: rule.name, method: $0) })) {
                ForEach(Self.methods, id: \.self) { Text($0.isEmpty ? "Như chung" : $0).tag($0) }
            }
            .labelsHidden().fixedSize()
        }
        // Switched off, the app's keys go through as typed whatever the input method.
        .disabled(rule.off)
        SettingRow(title: "Bảng mã") {
            Picker("Bảng mã", selection: Binding(get: { rule.charset }, set: { store.setRule(of: rule.app, name: rule.name, charset: $0) })) {
                ForEach(Self.charsets, id: \.self) { Text($0.isEmpty ? "Như chung" : $0).tag($0) }
            }
            .labelsHidden().fixedSize()
        }
        .disabled(rule.off)
        HStack {
            Text(rule.app).font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
            Spacer()
            Button("Xoá cài đặt riêng") {
                store.removeRule(of: rule.app, name: rule.name)
                open = nil
            }
        }
    }

    /// The applications open now that show windows, by name.
    private var running: [(id: String, name: String)] {
        let own = Bundle.main.bundleIdentifier ?? ""
        let apps = NSWorkspace.shared.runningApplications.filter { $0.activationPolicy == .regular }
        let all = apps.compactMap { app -> (id: String, name: String)? in
            guard let id = app.bundleIdentifier, id != own else { return nil }
            return (id, app.localizedName ?? id)
        }
        return all.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
    }

    private var addMenu: some View {
        Menu("Thêm app…") {
            ForEach(running, id: \.id) { app in
                let there = store.rules.contains { $0.app == app.id.lowercased() }
                Button(there ? "\(app.name): đã đặt riêng" : app.name) { add(app.id, app.name) }
            }
            Divider()
            Button("Chọn ứng dụng…") { choose() }
        }
        .fixedSize()
    }

    private func add(_ id: String, _ name: String) {
        store.setRule(of: id, name: name)
        open = id.lowercased()
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.application]
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url, let bundle = Bundle(url: url), let id = bundle.bundleIdentifier else { return }
        add(id, FileManager.default.displayName(atPath: url.path).replacingOccurrences(of: ".app", with: ""))
    }
}

/// The application's own icon. Decoration beside its name: not read out.
struct AppIcon: View {
    let bundle: String

    var body: some View {
        Group {
            if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle) {
                Image(nsImage: NSWorkspace.shared.icon(forFile: url.path)).resizable()
            } else {
                Image(systemName: "app.dashed").resizable().foregroundStyle(.secondary)
            }
        }
        .frame(width: 28, height: 28)
        .accessibilityHidden(true)
    }
}
