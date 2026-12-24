import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// The table of abbreviations: the two fields that add a line, a search, and the lines.
struct MacrosSection: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var key = ""
    @State private var text = ""
    @State private var wanted = ""
    /// The abbreviation being changed; nil while a line is added.
    @State private var editing: String?

    /// A form with thousands of rows is slow; a search brings any line up.
    private let most = 50

    var body: some View {
        let view = store.macroView(editing: editing, key: key, text: text, wanted: wanted)
        VStack(alignment: .leading, spacing: 8) {
            Text(editing.map { "Sửa gõ tắt “\($0)”" } ?? "Thêm gõ tắt")
            HStack(spacing: 8) {
                TextField("Chữ tắt", text: $key, prompt: Text("Chữ tắt")).frame(width: 110).onSubmit { put(view) }
                TextField("Chữ thay", text: $text, prompt: Text("Chữ thay")).onSubmit { put(view) }
                if editing != nil { Button("Huỷ", action: clear) }
                Button(view.button) { put(view) }.buttonStyle(.borderedProminent).disabled(!view.usable)
            }
            .textFieldStyle(.roundedBorder).labelsHidden()
            Text(view.hint).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 4)
        if view.count == 0 {
            Text("Chưa có gõ tắt nào. Thêm ở trên, hoặc nhập từ tệp. Đang dùng UniKey? Nhập tệp gõ tắt của nó (ukmacro.txt).")
                .font(.callout).foregroundStyle(.secondary)
        } else {
            TextField("Tìm gõ tắt", text: $wanted, prompt: Text("Tìm trong \(view.count) gõ tắt")).textFieldStyle(.roundedBorder).labelsHidden()
            if view.rows.isEmpty {
                Text("Không có gõ tắt nào khớp “\(wanted.trimmingCharacters(in: .whitespaces))”.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            ForEach(view.rows.prefix(most)) { row in
                HStack(spacing: 12) {
                    Text(row.key).fontWeight(.semibold).frame(width: 110, alignment: .leading)
                    Text(row.text).foregroundStyle(.secondary).lineLimit(1).truncationMode(.tail)
                    Spacer()
                    Button("Sửa") { (editing, key, text) = (row.key, row.key, row.text) }
                        .accessibilityLabel("Sửa gõ tắt \(row.key)")
                    Button { remove(row.key) } label: { Image(systemName: "trash") }
                        .accessibilityLabel("Xoá gõ tắt \(row.key)").help("Xoá")
                }
                .buttonStyle(.borderless)
            }
            if view.rows.count > most {
                Text("Còn \(view.rows.count - most) gõ tắt nữa. Tìm để thấy dòng cần sửa.")
                    .font(.callout).foregroundStyle(.secondary)
            }
        }
        HStack {
            Text("Đừng lưu mật khẩu vào đây.").font(.callout).foregroundStyle(.secondary)
            Spacer()
            Menu("Tệp") {
                Button("Nhập từ tệp…", action: importFile)
                Button("Xuất cho UniKey…") { exportFile(unikey: true) }.disabled(view.count == 0)
                Button("Xuất bản sao đầy đủ…") { exportFile(unikey: false) }.disabled(view.count == 0)
            }
            .fixedSize()
        }
    }

    private func clear() {
        (editing, key, text) = (nil, "", "")
    }

    private func put(_ view: SettingsStore.MacroView) {
        if view.usable, store.putMacro(editing: editing, key: key, text: text) { clear() }
    }

    private func remove(_ row: String) {
        if editing == row { clear() }
        store.removeMacro(row)
    }

    private func importFile() {
        let panel = NSOpenPanel()
        panel.title = "Nhập gõ tắt từ tệp"
        panel.allowedContentTypes = [.plainText]
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let file = panel.url { store.importMacros(from: file) }
    }

    private func exportFile(unikey: Bool) {
        let panel = NSSavePanel()
        panel.title = unikey ? "Xuất cho UniKey" : "Xuất bản sao đầy đủ"
        panel.nameFieldStringValue = unikey ? "ukmacro.txt" : "ngosen-macros.txt"
        panel.allowedContentTypes = [.plainText]
        if panel.runModal() == .OK, let file = panel.url { store.exportMacros(to: file, unikey: unikey) }
    }
}

/// The chat abbreviations of the core, each with its switch to keep it as typed. They open in a
/// sheet: fifty rows put into the page's form leave its other rows drawn over each other.
struct ChatList: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var open = false

    var body: some View {
        HStack {
            Text("Chữ nào muốn luôn để nguyên như gõ thì chọn trong danh sách.").font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button("Xem danh sách") { open = true }
        }
        .sheet(isPresented: $open) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Chữ viết tắt khi chat").font(.headline)
                // Read when shown: the input method counts in the same file.
                List(store.chatRows()) { row in
                    HStack(spacing: 12) {
                        Text(row.key).fontWeight(.semibold).frame(width: 90, alignment: .leading)
                        Text(row.text).foregroundStyle(.secondary)
                        Spacer()
                        Toggle("Để nguyên", isOn: Binding(get: { row.kept }, set: { store.keepChat(row.key, $0) }))
                            .toggleStyle(.checkbox)
                            .accessibilityLabel("Để nguyên \(row.key)")
                    }
                }
                .id(store.chatStamp)
                .listStyle(.inset(alternatesRowBackgrounds: true))
                HStack {
                    Text("Chữ đã chọn để nguyên đứng đầu danh sách.").font(.callout).foregroundStyle(.secondary)
                    Spacer()
                    Button("Xong") { open = false }.keyboardShortcut(.defaultAction)
                }
            }
            .padding(20)
            .frame(width: 460, height: 480)
            .tint(enamel)
        }
    }
}

/// The user's own words: a box that adds one and the list, in a sheet like the chat abbreviations.
struct MineList: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var open = false
    @State private var typed = ""
    @FocusState private var typing: Bool

    var body: some View {
        let view = store.mineView(typed: typed)
        HStack {
            Text(view.count == 0 ? "Chưa có chữ nào." : "Đang có \(view.count) chữ.").font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button("Xem và thêm chữ") { open = true }
        }
        .sheet(isPresented: $open) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Chữ của tôi").font(.headline)
                HStack {
                    TextField("Chữ muốn thêm", text: $typed, prompt: Text("Chữ muốn thêm, ví dụ: pắk"))
                        .labelsHidden().textFieldStyle(.roundedBorder).focused($typing).onSubmit(add)
                    Button("Thêm", action: add).disabled(!view.usable)
                }
                // The line is always there, so the list does not jump while a word is typed.
                Text(view.hint.isEmpty ? " " : view.hint).font(.callout).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                if view.words.isEmpty {
                    Text("Chưa có chữ nào. Thêm chữ Ngó Sen hay trả về phím đã gõ, như tên riêng.")
                        .font(.callout).foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List(view.words, id: \.self) { word in
                        HStack {
                            Text(word)
                            Spacer()
                            Button { store.removeWord(word) } label: { Image(systemName: "trash") }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Xoá chữ \(word)").help("Xoá")
                        }
                    }
                    .listStyle(.inset)
                }
                HStack {
                    Spacer()
                    Button("Xong") { open = false }.keyboardShortcut(.cancelAction)
                }
            }
            .padding(20)
            .frame(width: 420, height: 440)
            .tint(enamel)
            .onAppear { typing = true }
        }
    }

    private func add() {
        if store.addWord(typed) { typed = "" }
        typing = true
    }
}

/// The new words the word store learned, in a sheet: found by typing, forgotten one by one or
/// all at once.
struct LearnedList: View {
    @EnvironmentObject private var store: SettingsStore
    @State private var open = false
    @State private var wanted = ""
    @State private var view = SettingsStore.LearnedView()
    @State private var asking = false

    var body: some View {
        HStack {
            Text("Chữ không có trong bảng đoán mà bạn hay gõ, như tên riêng.").font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button("Xem chữ đã học") { open = true }
        }
        .sheet(isPresented: $open) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Chữ đã học").font(.headline)
                Text("Chữ không có trong bảng đoán mà bạn hay gõ, như tên riêng. Ngó Sen học nhầm chữ nào thì bấm Quên chữ đó.")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                Text(view.line)
                if view.count > 0 {
                    TextField("Tìm chữ", text: $wanted, prompt: Text("Tìm chữ"))
                        .labelsHidden().textFieldStyle(.roundedBorder)
                }
                if view.words.isEmpty {
                    Text(view.count > 0 ? "Không có chữ nào khớp." : "")
                        .font(.callout).foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List(view.words, id: \.self) { word in
                        HStack {
                            Text(word)
                            Spacer()
                            Button("Quên") { store.forgetLearned(word); read() }
                                .accessibilityLabel("Quên chữ \(word)")
                        }
                    }
                    .listStyle(.inset)
                }
                HStack {
                    Button("Quên hết…", role: .destructive) { asking = true }.disabled(view.count == 0)
                    Spacer()
                    Button("Xong") { open = false }.keyboardShortcut(.cancelAction)
                }
            }
            .padding(20)
            .frame(width: 420, height: 460)
            .tint(enamel)
            .onAppear(perform: read)
            .onChange(of: wanted) { _ in read() }
            .confirmationDialog("Quên những gì Đoán dấu đã học?", isPresented: $asking) {
                Button("Quên hết", role: .destructive) { store.forgetLearned(nil); read() }
                Button("Thôi", role: .cancel) {}
            } message: {
                Text("Đoán dấu sẽ chỉ đoán theo bảng, như trên máy mới cài. “Chữ của tôi” ở trang Nâng cao vẫn giữ. Việc này không hoàn tác được.")
            }
        }
    }

    private func read() {
        view = store.learnedView(wanted: wanted)
    }
}
