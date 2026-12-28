<div align="center">

<img src="app/Resources/AppIcon-source.png" alt="Logo Ngó Sen" width="128">

# Ngó Sen cho macOS

**Bộ gõ tiếng Việt dùng InputMethodKit, với lõi gõ chung cho macOS, Linux và Windows.**

[![Release](https://img.shields.io/github/v/release/ngosen/macngosen?include_prereleases&label=version&color=1f6e5c)](https://github.com/ngosen/macngosen/releases)
[![License](https://img.shields.io/badge/license-GPL--3.0-1f6e5c)](LICENSE)
[![macOS](https://img.shields.io/badge/macOS-13%2B-c9a96e)](#cai-dat)
[![Stars](https://img.shields.io/github/stars/ngosen/macngosen?style=flat&label=stars&color=c9a96e)](https://github.com/ngosen/macngosen/stargazers)

[Tính năng](#tinh-nang) · [Cài đặt](#cai-dat) · [Cửa sổ cài đặt](#cua-so-cai-dat) · [Ứng dụng đã thử](#ung-dung-da-thu) · [Gỡ cài đặt](#go-cai-dat) · [English](#english)

</div>

---

**Ngó Sen cho macOS** là bộ gõ tiếng Việt miễn phí, mã nguồn mở, dành cho macOS 13 trở lên. Đây là một bộ gõ thật của macOS: chọn từ menu nhập liệu như bàn phím có sẵn của hệ thống, không móc bàn phím, trừ khoảnh khắc chèn mẫu nhiều dòng vào Zalo: phím gõ tiếp được giữ tối đa khoảng 1,2 giây rồi gõ lại sau mẫu, không lưu và không ghi nhật ký. Ngó Sen dùng chung lõi gõ với [bản Linux](https://github.com/ngosen/ngosen) và [bản Windows](https://github.com/ngosen/wingosen).

> **Tình trạng:** 0.1.14 là bản phát hành thử, chưa được Apple công chứng vì việc đó cần tài khoản Apple Developer trả phí 99 USD mỗi năm mà dự án chưa có. Trình cài của một bản trước đã được dùng trên máy của người duy trì (macOS 27.3, Apple silicon), vốn đã có các bản cũ. Bản 0.1.14 đã được cài và gõ thử trên máy ảo macOS 26.7.5 dùng chip Intel, nhưng chưa chạy trên máy Mac Intel thật. Các tính năng mới của 0.1.14 chưa được thử trên Apple silicon, trừ phím chuyển Anh/Việt. Trình cài vẫn chưa được thử trên máy chưa từng có Ngó Sen.

### Điểm khác biệt

Ngó Sen dùng **InputMethodKit**, hệ thống dành cho bộ gõ của macOS. Nhờ vậy:

- **Sửa chữ ngay tại chỗ:** ở nơi ứng dụng cho phép, từ trước con trỏ được viết lại trực tiếp, không có gạch chân. Khi chưa có quyền Accessibility, Google Docs, Vivaldi, VS Code, Warp, Alacritty và Rio dùng chữ có gạch chân của macOS. Arc được xử lý theo cách này nhưng chưa được đo.
- **Hợp với từng loại ứng dụng:** ô nhập thông thường, trình duyệt, Google Docs, trình soạn mã và terminal có cách sửa chữ riêng; bảng phía dưới ghi rõ từng nhóm.
- **Chung quyết định gõ giữa ba hệ điều hành:** phần quyết định viết bằng Rust và dùng chung với các bản Linux, Windows; lớp macOS viết bằng Swift; cửa sổ cài đặt dùng SwiftUI và mang giao diện macOS.
- **Không chạm vào mật khẩu:** khi ứng dụng giữ Secure Input, Ngó Sen chuyển phím qua nguyên trạng. Nhật ký chỉ ghi sự kiện, không bao giờ ghi chữ đã gõ.

### Những tiện ích đáng chú ý

- **Gõ và sửa chữ:** Telex, VNI, Telex + VNI; giữ đúng từ tiếng Anh; sửa chữ gõ sai và đoán dấu nếu bạn bật.
- **Gõ nhanh:** bảng gõ tắt, mẫu nhiều dòng, nhập tệp UniKey, chữ viết tắt khi chat, viết hoa đầu câu, hai dấu cách thành dấu chấm và hai dấu gạch ngang thành gạch dài.
- **Mang cài đặt theo mình:** quy tắc riêng cho từng ứng dụng, Chữ của tôi, chuyển mã và tệp sao lưu dùng chung với Ngó Sen trên Windows và Linux.

## Mục lục

- [✨ Tính năng nổi bật](#tinh-nang)
- [📦 Cài đặt](#cai-dat)
- [🔐 Thiết lập sau khi cài](#thiet-lap-sau-khi-cai)
- [⚙️ Cửa sổ cài đặt](#cua-so-cai-dat)
- [🖥️ Ứng dụng đã thử](#ung-dung-da-thu)
- [🗑️ Gỡ cài đặt](#go-cai-dat)
- [🛠️ Dành cho nhà phát triển](#nha-phat-trien)
- [📜 Giấy phép](#giay-phep)
- [English](#english)

<a id="tinh-nang"></a>

## ✨ Tính năng nổi bật

- **Kiểu gõ:** Telex, VNI hoặc Telex + VNI; đặt dấu thanh kiểu cũ (`hòa`) hoặc kiểu mới (`hoà`).
- **Chuyển Anh/Việt:** bấm `Option+Z`, hoặc bấm chữ **V**/**E** trên thanh menu. Có thể đổi sang `Option+Shift` hoặc tắt phím này trong cài đặt.
- **Giữ đúng từ không phải tiếng Việt:** một từ như `issue` được trả lại đúng như đã gõ. Từ bắt đầu bằng `/`, như lệnh hay đường dẫn, cũng được giữ nguyên. Bạn có thể bật **Ưu tiên từ tiếng Anh trùng phím**.
- **Sửa lỗi khi bấm `Space`:** Ngó Sen tự bỏ phím gõ dư sau một từ (`dduowjcd` → `được`) và tách hai từ gõ liền (`coongty` → `công ty`). Hai cách sửa này không có công tắc riêng. **Sửa lỗi hỏi, ngã** bật sẵn và có thể tắt. Bấm `Backspace` ngay sau đó để lấy lại chữ trước khi sửa. Các cách sửa này không chạy trong terminal và thanh địa chỉ.
- **Sửa chữ gõ sai và đoán dấu** *(đều tắt sẵn):* `xem phmi` → `xem phim`, `toi di hoc` → `toi đi học`. Khi bật **Sửa chữ gõ sai**, Ngó Sen còn đưa phím gõ nhầm qua dấu cách về đúng từ (`truowc s` → `trước`). Cách sửa qua dấu cách không chạy trong trình duyệt họ Chrome, VS Code, terminal và thanh địa chỉ. Bấm `Backspace` ngay sau khi Ngó Sen đổi chữ để lấy lại dạng đã gõ. Ngó Sen có thể học từ có dấu bạn gõ và chỉ lưu trên máy này. Bạn có thể tắt việc học, quên một từ hoặc quên hết.
- **Gõ tắt:** quản lý bằng một bảng, nhập được tệp của UniKey và dùng được cả chữ tắt có chữ số hoặc ký hiệu như `a1`, `>=`. Chữ tắt có thể bung khi gõ dấu câu ngay sau, như `a1,`. Trong terminal, chữ tắt vẫn chỉ bung khi bấm `Space`. Ở trang **Gõ nhanh**, bấm **Soạn mẫu nhiều dòng…** để soạn mẫu như tin báo giá hoặc số tài khoản, tối đa 2.000 ký tự. Gõ chữ tắt rồi bấm `Space` để hiện cả mẫu. Mẫu nhiều dòng chỉ dùng được trong Zalo (bản cài trên máy, ở ô soạn tin), TextEdit và Notes. Cả ba đều cần cấp quyền Accessibility cho Ngó Sen. Trong Zalo, nếu bạn gõ tiếp quá nhanh ngay sau khi bấm `Space` hoặc khi máy đang bận, Ngó Sen có thể giữ nguyên chữ tắt để chữ gõ tiếp không rơi vào giữa mẫu. Khi đó, xoá chữ tắt rồi gõ lại. Ở nơi khác, chữ tắt của mẫu giữ nguyên như đã gõ. Ngó Sen chỉ điền chữ, không bao giờ tự bấm gửi và không dùng clipboard.
- **Chữ viết tắt khi chat** *(tắt sẵn):* `ko` → `không`, `dc` → `được`. Bấm `Backspace` ngay sau khi bung để lấy lại chữ viết tắt.
- **Gõ nhanh:** có thể bật **Tự viết hoa đầu câu**, **Tự viết hoa đầu dòng**, đổi hai lần `Space` thành dấu chấm hoặc đổi `--` thành gạch dài. Các mục này đều tắt sẵn.
- **Chuyển mã:** đổi chữ giữa `TCVN3`, `VNI Windows` và `Unicode` trong cửa sổ cài đặt, hoặc đổi thẳng đoạn đang chọn bằng `Control+Shift+F9` hay `Control+Option+F9`. Phím tắt này tắt cho tới khi bạn chọn một tổ hợp.
- **Theo từng ứng dụng:** tắt Ngó Sen trong một ứng dụng, hoặc dùng kiểu gõ khác riêng cho ứng dụng đó.
- **Sao lưu:** tệp sao lưu đọc được trên Ngó Sen cho macOS, Windows và Linux.
- **Chữ của tôi:** những từ tự thêm vào danh sách này luôn được tính là tiếng Việt và không bị đổi lại.
- **Phím chốt chữ:** nhấp riêng `Control` lần đầu để giữ từ như đang hiện. Trong TextEdit, Safari và Terminal của Apple, nhấp tiếp để đổi qua lại giữa chữ có dấu và các phím đã gõ (`việt` ↔ `vieejt`). Trong Chrome và iTerm2, phím này chỉ giữ từ.
- **Đổi dấu thanh giữa từ:** trong TextEdit và Notes, đặt con trỏ giữa từ rồi gõ phím dấu để đổi dấu mà con trỏ vẫn đứng yên (`nh|anh` + `s` → `nh|ánh`). Bấm lại phím đó để bỏ dấu.
- **Bảng mã đầu ra:** Unicode, TCVN3 hoặc VNI Windows.
- **Báo khi có bản mới** *(bật sẵn):* Ngó Sen hỏi GitHub mỗi ngày một lần. Khi có bản mới, thông báo hiện trong menu nhập liệu và trang **Giới thiệu**. Bạn có thể tắt ở trang này. Muốn cập nhật, bạn tự tải và cài bản mới. Phần xử lý phím không dùng mạng.

<a id="cai-dat"></a>

## 📦 Cài đặt

### Tải bản dựng sẵn

> Các tệp 0.1.0 và 0.1.1 đã được gỡ vì cài xong Ngó Sen không hiện trong danh sách bộ gõ của macOS. Từ bản 0.1.2, trình cài đã được sửa. Hãy đăng xuất rồi đăng nhập lại sau khi cài.

1. Tải `NgoSen-0.1.14.dmg` từ [trang Releases](https://github.com/ngosen/macngosen/releases).
2. Mở tệp rồi nhấp đúp **Cài Ngó Sen.pkg**.
3. Khi macOS từ chối, vào **System Settings > Privacy & Security**, cuộn xuống và bấm **Open Anyway** (**Vẫn mở**) bên cạnh tên trình cài đặt. Chạy trình cài đặt lần nữa rồi nhập mật khẩu quản trị viên.
4. Đăng xuất rồi đăng nhập lại.
5. Vào **System Settings > Keyboard > Input Sources > Edit > + > Vietnamese** và thêm **Ngó Sen**.
6. Chọn **Ngó Sen** từ biểu tượng bàn phím trên thanh menu.

Bản cài đặt có tên **Ngó Sen**; bản build từ mã nguồn có tên **Ngó Sen Dev**. Có thể cài cả hai cùng lúc.

Ngó Sen chưa tự động cập nhật. Khi có bản mới, tải về và cài đè lên bản cũ. Sau mỗi lần cập nhật, nếu dùng quyền Accessibility, hãy xóa Ngó Sen khỏi danh sách Accessibility rồi thêm lại. Không có quyền này vẫn gõ được tiếng Việt; ở một số nơi, từ đang gõ có gạch chân.

Bản dựng chạy trên Apple silicon. Phần dành cho Intel có trong tệp, mới được chạy trong máy ảo macOS 26.7.5 và chưa chạy trên máy Mac Intel thật.

### Tự build từ mã nguồn

Cần có:

- **Xcode Command Line Tools:** mở Terminal và chạy `xcode-select --install`.
- **Rust:** cài bằng [rustup](https://rustup.rs).

Sau đó chạy bốn lệnh:

```sh
git clone https://github.com/ngosen/macngosen.git
cd macngosen
tools/build.sh
tools/install.sh
```

`tools/build.sh` tải đúng phiên bản lõi dùng chung đã được ghim và tạo `build/NgoSenDev.app`. `tools/install.sh` chép ứng dụng vào `~/Library/Input Methods` cho tài khoản hiện tại, không hỏi mật khẩu quản trị viên, rồi yêu cầu macOS đăng ký bộ gõ. Danh sách nguồn nhập trước khi cài được lưu trong `~/Library/Application Support/macngosen-dev`.

Mở **System Settings > Keyboard > Input Sources > Edit > + > Vietnamese**, thêm **Ngó Sen Dev**, rồi chọn nó từ biểu tượng bàn phím trên thanh menu. Nếu chưa thấy trong danh sách, hãy đăng xuất rồi đăng nhập lại.

### Máy Mac dùng Intel

Bản universal có thể được tạo bằng các lệnh sau:

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
UNIVERSAL=1 tools/build.sh
tools/install.sh
```

Phần dành cho Intel của bản này mới được chạy trong máy ảo macOS 26.7.5 và chưa chạy trên máy Mac Intel thật. Ngó Sen được phát triển và đo chủ yếu trên Apple silicon.

### Cập nhật

Trong repository đã tải về, chạy:

```sh
git pull
tools/build.sh
tools/install.sh
```

Bản build theo cách này được ký *ad hoc*, nên macOS quên quyền Accessibility sau mỗi lần build lại. Không có quyền đó vẫn gõ được tiếng Việt, một số nơi có gạch chân.

> **Tránh xung đột:** OpenKey, EVKey, GoTiengViet và các công cụ gõ khác chạy cùng lúc có thể tranh nhau xử lý phím. Hãy thoát chúng khi dùng Ngó Sen.

Repository đã tạo được trình cài đặt thật. Ví dụ:

```sh
RELEASE=1 VERSION=0.1.14 tools/build.sh
VERSION=0.1.14 tools/package.sh
```

Hai lệnh này tạo `build/NgoSen-0.1.14.dmg`, bên trong có trình cài Ngó Sen vào `/Library/Input Methods` cho mọi người dùng. Trình cài đặt chưa được thử rộng rãi.

<a id="thiet-lap-sau-khi-cai"></a>

## 🔐 Thiết lập sau khi cài

**Không cần cấp quyền nào để gõ tiếng Việt trong các ứng dụng đã thử.** Thiếu quyền Accessibility, chữ đang gõ có gạch chân trong VS Code, Google Docs, Vivaldi, Warp, Alacritty và Rio. Arc được xử lý theo cách này nhưng chưa được đo. Muốn gõ thẳng ở những nơi này, cấp quyền cho **Ngó Sen** trong **System Settings > Privacy & Security**. Trang **Kiểm tra máy** cho biết quyền đã được cấp hay chưa.

Nếu bật Accessibility làm VS Code chuyển sang chế độ đọc màn hình, thêm cài đặt sau vào VS Code:

```json
"editor.accessibilitySupport": "off"
```

<a id="cua-so-cai-dat"></a>

## ⚙️ Cửa sổ cài đặt

Khi Ngó Sen là bàn phím đang dùng, mở biểu tượng bàn phím trên thanh menu, tìm phần mang tên bộ gõ rồi chọn **Cài đặt…**. Mọi thay đổi được lưu ngay và có thể hoàn tác.

Ngay trong menu nhập liệu có các lựa chọn **Gõ tiếng Việt**, **Telex**, **VNI**, **Telex + VNI**, cách đặt dấu thanh và **Tắt trong \<tên ứng dụng\>**.

- **Gõ chữ:** công tắc gõ tiếng Việt, mục chọn phím chuyển Anh/Việt và kiểu gõ, cùng các mục **Sửa chữ gõ sai** và học từ.
- **Gõ nhanh:** bảng gõ tắt, nút **Soạn mẫu nhiều dòng…**, mục nhập tệp UniKey, chữ viết tắt khi chat và hai công tắc **Tự viết hoa đầu câu**, **Tự viết hoa đầu dòng**.
- **Theo từng app:** tắt Ngó Sen hoặc chọn kiểu gõ riêng cho từng ứng dụng. Ứng dụng điều khiển máy từ xa và máy ảo (AnyDesk, TeamViewer, Parallels…) tắt sẵn, vì máy bên kia có bộ gõ riêng; bạn có thể bật lại.
- **Chuyển mã:** đổi giữa Unicode, TCVN3 và VNI Windows trong cửa sổ hoặc trên đoạn chữ đang chọn.
- **Sao lưu:** lưu và khôi phục cài đặt bằng tệp dùng chung với Ngó Sen trên Windows và Linux.
- **Nâng cao:** **Sửa lỗi hỏi, ngã**, **Đoán dấu**, **Ưu tiên từ tiếng Anh trùng phím**, **Phím chốt chữ**, cách đặt dấu thanh, Chữ của tôi, bảng mã đầu ra và các tuỳ chọn ít dùng khác.
- **Kiểm tra máy:** kiểm tra những gì Ngó Sen cần trên máy này, lưu nhật ký 15 phút gần nhất kèm thông tin máy vào một tệp và sao chép báo cáo. Nhật ký và báo cáo không chứa chữ đã gõ.
- **Giới thiệu:** thông tin về Ngó Sen và công tắc **Báo khi có bản mới**.

<details>
<summary><b>Cấu hình dành cho người rành kỹ thuật</b></summary>

Bản build từ mã nguồn lưu cài đặt trong miền preferences `io.github.ngosen.inputmethod.NgoSenDev`. Bản tải xuống dùng miền `io.github.ngosen.inputmethod.NgoSen`. `PlainApps` là danh sách mã định danh của các ứng dụng cần gõ nguyên trạng; dấu `*` ở cuối khớp với phần đầu của mã định danh:

```sh
defaults write io.github.ngosen.inputmethod.NgoSenDev PlainApps -array "dev.warp.Warp-Stable" "com.example.*"
```

Tìm mã định danh của một ứng dụng:

```sh
osascript -e 'id of app "Warp"'
```

Xóa danh sách:

```sh
defaults delete io.github.ngosen.inputmethod.NgoSenDev PlainApps
```

</details>

<a id="ung-dung-da-thu"></a>

## 🖥️ Ứng dụng đã thử

Ngó Sen tự chọn cách xử lý chữ cho từng nhóm ứng dụng:

| Nhóm ứng dụng | Cách xử lý chữ |
| :--- | :--- |
| **Ứng dụng Mac thông thường** *(TextEdit, Spotlight và ô tìm kiếm Apps)* | Viết lại từ ngay tại chỗ rồi đọc lại kết quả. |
| **Safari** | Viết lại ngay tại chỗ. |
| **Firefox** | Viết lại ngay tại chỗ, cả trong thanh địa chỉ. Google Docs xem dòng riêng bên dưới. Zen, LibreWolf, Waterfox, Floorp, Tor Browser và Mullvad Browser dùng cùng quy tắc. |
| **Chrome, Edge, Brave và Opera** | Gõ trực tiếp trong thanh địa chỉ và trên trang, không gạch chân và không cần quyền Accessibility. Chỉ sửa từ được gõ từ đầu, vì trình duyệt báo văn bản chậm một bước. Trong thanh địa chỉ, gõ tắt có ký hiệu, viết hoa đầu câu, sửa chữ và đoán dấu được chủ ý tắt. |
| **Vivaldi và Arc** | Thiếu quyền Accessibility: chữ đang gõ có gạch chân. Có quyền: gõ trực tiếp. Arc chưa được đo. |
| **Google Docs** *(trong trình duyệt họ Chrome và Firefox)* | Có quyền Accessibility: gõ thẳng, không gạch chân. Thiếu quyền: gạch chân chữ đang gõ; trong Firefox, chữ đầu tiên sau khi mở tài liệu có thể chưa có dấu. |
| **VS Code** | Thiếu quyền Accessibility: trình soạn thảo và terminal gạch chân chữ đang gõ. Có quyền: gõ trực tiếp; cửa sổ mới gạch chân khoảng hai giây rồi chuyển sang gõ trực tiếp. Các biến thể của VS Code và Cursor dùng cùng quy tắc. |
| **Ứng dụng Electron khác (Zalo, Discord, Antigravity, ô tìm kiếm của Obsidian)** | Gõ trực tiếp như trong Chrome, không cần quyền Accessibility. Zalo đã được gõ thử trong ô chat. Discord mới được thử ở màn hình đăng nhập. Ứng dụng Electron có terminal bên trong mà không phải VS Code hay biến thể của nó thì chưa được hỗ trợ đầy đủ. |
| **Terminal** | Ghostty, kitty, WezTerm, Hyper, Tabby, cmux, iTerm2 và Terminal của Apple gõ trực tiếp, không gạch chân và không cần quyền Accessibility. Warp, Alacritty, Rio và terminal của VS Code gạch chân chữ đang gõ khi thiếu quyền, và gõ trực tiếp khi có quyền. Trong terminal, gõ tắt chỉ bung khi bấm `Space` (`Enter` chạy dòng lệnh như đã gõ); sửa chữ và đoán dấu không chạy. |
| **Ứng dụng điều khiển máy từ xa** | Để nguyên các phím cho máy bên kia xử lý. |
| **Trường mật khẩu** | Chuyển phím qua nguyên trạng. |
| **Các trình duyệt WebKit khác** | Dùng quy tắc của Safari. |

Các ứng dụng chỉ được ghi là dùng chung quy tắc — trình duyệt WebKit khác, trình duyệt họ Firefox khác, biến thể VS Code và Cursor — chưa được tự đo trên máy này.

**Giới hạn đã biết:**

- Trên Chrome và Edge, nếu một trang xóa sạch ô nhập giữa lúc đang gõ một từ, từ đó được giữ nguyên không dấu.
- Zalo đôi khi không nhận Ngó Sen ngay sau khi đổi bàn phím. Đổi bàn phím lại lần nữa thường là được.
- Trong terminal, Ngó Sen không nhận ra mật khẩu do máy từ xa hỏi hoặc do một chương trình tự vẽ. Riêng iTerm2, khi có quyền Accessibility thì nhận ra nếu câu hỏi kết thúc bằng dấu hai chấm. Ở các trường hợp còn lại, hãy chuyển sang bàn phím ABC khi nhập những mật khẩu này. Mật khẩu được hỏi trên máy Mac này, như `sudo`, vẫn được nhận ra.
- Khi phím đến cực nhanh, cách nhau 20 ms, trong lúc VS Code đang bận, dấu có thể lệch một chữ.
- Trong terminal của VS Code, khi thiếu quyền Accessibility, gõ nhanh trên máy chậm có thể mất chữ. Lỗi ở xterm.js, thành phần VS Code dùng ([bản sửa đang mở](https://github.com/xtermjs/xterm.js/pull/6275)). Có quyền thì không mất chữ.
- Trong terminal của VS Code, khi có quyền Accessibility, bấm `Enter` ngay sau phím dấu có thể gửi dòng lệnh trước khi chữ kịp sửa.
- Trong Terminal của Apple, nếu Ngó Sen nhận nhầm một từ tiếng Anh là tiếng Việt, bấm `Enter` ngay sau từ đó sẽ chạy lệnh đúng như đang hiện. Chẳng hạn, gõ `less` mà thấy `les` thì lệnh chạy là `les`. Bấm `Space` trước `Enter` để lấy lại từ đã gõ. iTerm2 không gặp lỗi này.
- Tự sửa chính tả của macOS có thể đổi chữ sau khi Ngó Sen gõ xong, như `đi` thành `dì` trong TextEdit và Safari. Bạn có thể tắt **Correct spelling automatically** trong **System Settings > Keyboard > Text Input > Edit**.

<a id="go-cai-dat"></a>

## 🗑️ Gỡ cài đặt

Để gỡ bản tải xuống, xóa **Ngó Sen** trong **System Settings > Keyboard > Input Sources**, rồi xóa `/Library/Input Methods/NgoSen.app`. macOS sẽ hỏi mật khẩu quản trị viên. Cài đặt và các từ đã học vẫn nằm trong `~/Library/Preferences` và `~/Library/Application Support/io.github.ngosen.inputmethod.NgoSen`.

Để gỡ bản build từ mã nguồn, xóa **Ngó Sen Dev** trong **System Settings > Keyboard > Input Sources**, rồi chạy lệnh sau trong repository:

```sh
tools/uninstall.sh
```

Script xóa ứng dụng và báo những gì còn lại. Cài đặt và các từ đã học vẫn nằm trong `~/Library/Preferences` và `~/Library/Application Support/io.github.ngosen.inputmethod.NgoSenDev`; chỉ xóa chúng bằng tay khi bạn không muốn giữ lại.

<a id="nha-phat-trien"></a>

## 🛠️ Dành cho nhà phát triển

- `tools/check.sh`: chạy test Rust, build `build/NgoSenDev.app` và thực hiện 15 phép kiểm tra bundle. Hãy chạy trước khi merge.
- `tools/measure`: gõ qua bộ gõ đã cài vào các cửa sổ do chính công cụ mở, rồi so sánh giá trị thật. Xem [AGENTS.md](AGENTS.md) để biết các chế độ đo.
- `crates/macngosen-field`: quyết định cách gõ, giao diện C; phần cần test không nhập thư viện macOS.
- `crates/macngosen-settings`: các trang, hàng và câu chữ của cửa sổ cài đặt, dùng chung với cửa sổ Windows.
- `app/`: lớp Swift và cửa sổ SwiftUI.
- `tools/`: build, cài đặt, kiểm tra, đóng gói và đo trên ứng dụng thật.

Báo lỗi tại [github.com/ngosen/macngosen/issues](https://github.com/ngosen/macngosen/issues).

<a id="giay-phep"></a>

## 📜 Giấy phép

Ngó Sen cho macOS phát hành theo GPL-3.0-only. Lõi gõ `ngosen-bamboo` dùng chung với [Ngó Sen trên Linux](https://github.com/ngosen/ngosen) và [Windows](https://github.com/ngosen/wingosen), phát hành theo LGPL-2.1-or-later; lõi này được xây dựng trên [bamboo-core](https://github.com/bamboo-vi/bamboo-core), phát hành theo MIT. Bảng từ dùng để đoán dấu lấy từ [Tim Sen](https://github.com/ngosen/timsen) (Wikipedia tiếng Việt, CC BY-SA 4.0, và FineWeb-2, ODC-By 1.0). Danh sách từ tiếng Anh lập từ [Moby Words](https://en.wikipedia.org/wiki/Moby_Project) (Grady Ward, phạm vi công cộng), chọn theo số đếm từ Wikipedia, Wikiquote, Wikivoyage và Wikibooks tiếng Anh (CC BY-SA 4.0). Danh sách chính tả và chữ viết tắt do Ngó Sen lập, dựa trên số đếm từ [FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2) (ODC-By 1.0). Ghi công đầy đủ nằm trong các tệp `.license` của ứng dụng.

<a id="english"></a>

## English

Ngó Sen for macOS is a free, open-source Vietnamese input method built with InputMethodKit and sharing its Rust typing core with [Ngó Sen for Linux](https://github.com/ngosen/ngosen) and [Windows](https://github.com/ngosen/wingosen). The prebuilt `NgoSen-0.1.14.dmg` from [Releases](https://github.com/ngosen/macngosen/releases) is a pre-release. The installer for an earlier release was used on the maintainer's Mac (macOS 27.3, Apple silicon), which already had an older version of Ngó Sen. Version 0.1.14 was installed and tested by typing in an Intel macOS 26.7.5 virtual machine. It has yet to run on a physical Intel Mac. The new features in 0.1.14 have yet to be tested on Apple silicon, except for the shortcut for switching between English and Vietnamese. The installer has yet to be tested on a machine that has never had Ngó Sen. After installing, log out and back in, then add **Ngó Sen** under Vietnamese input sources. It is not notarized because the project does not yet have a paid Apple Developer account, so you must allow the installer in **System Settings > Privacy & Security**. Building from source is also possible. It requires macOS 13 or later and is licensed under GPL-3.0-only. The rest of this page is in Vietnamese.
