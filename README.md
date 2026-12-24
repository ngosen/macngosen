# Ngó Sen cho macOS

Ngó Sen cho macOS là bản macOS của bộ gõ tiếng Việt Ngó Sen. Lõi gõ dùng chung
với [Ngó Sen trên Linux](https://github.com/ngosen/ngosen) và
[Windows](https://github.com/ngosen/wingosen). Đây là bản phát hành sớm 0.1.0.

## Tải và cài

Ngó Sen cần macOS 13 trở lên. Bản phát hành được xây dựng cho máy Apple silicon
và Intel. Phần dành cho Intel chưa được chạy trên máy Mac Intel thật.

Tải tệp `NgoSen-0.1.0.dmg` từ [trang phát hành](https://github.com/ngosen/macngosen/releases).

1. Mở tệp `.dmg`.
2. Bấm đúp vào `Cài Ngó Sen.pkg`.
3. macOS sẽ từ chối trình cài đặt ở lần đầu vì bản phát hành chưa được Apple
   công chứng. Mở **Cài đặt hệ thống > Quyền riêng tư & Bảo mật** (System
   Settings > Privacy & Security). Cuộn xuống và bấm **Vẫn mở** bên cạnh dòng
   có tên `Cài Ngó Sen.pkg`.
4. Trình cài đặt hỏi mật khẩu quản trị viên và cài Ngó Sen vào
   `/Library/Input Methods`.
5. Mở **Cài đặt hệ thống > Bàn phím > Nguồn đầu vào** (System Settings >
   Keyboard > Input Sources). Thêm **Ngó Sen** trong mục tiếng Việt. Nếu chưa
   thấy Ngó Sen, hãy đăng xuất rồi đăng nhập lại.
6. Chọn Ngó Sen từ biểu tượng bàn phím trên thanh menu.

Ngó Sen chưa tự động cập nhật. Khi có bản mới, hãy tải và cài lại.

## Gõ được ở đâu

Ngó Sen có các kiểu gõ Telex, VNI và Telex + VNI. Chọn **Cài đặt…** trong menu
nhập liệu để mở cửa sổ cài đặt. Cửa sổ có các trang Gõ chữ, Gõ nhanh, Theo từng
app, Chuyển mã, Sao lưu, Nâng cao, Kiểm tra máy và Giới thiệu.

Ngó Sen hỗ trợ gõ tắt. Tính năng sửa từ gõ sai và đoán dấu được tắt theo mặc
định. Ngó Sen có thể chuyển văn bản TCVN3 và VNI Windows sang Unicode. Tệp sao
lưu dùng chung được với Ngó Sen trên Windows và Linux.

Ngó Sen hoạt động trong các ứng dụng thông thường, Safari, Chrome và các trình
duyệt cùng họ, Google Docs, VS Code, Terminal, iTerm2 và Warp. Gõ trong Warp và
terminal của VS Code cần cấp quyền Trợ năng cho Ngó Sen. Nếu chưa cấp quyền, hai
nơi này gõ không dấu. Những nơi khác vẫn hoạt động.

Báo lỗi tại [GitHub Issues](https://github.com/ngosen/macngosen/issues).

## Gỡ

Xóa **Ngó Sen** khỏi Nguồn đầu vào. Sau đó xóa
`/Library/Input Methods/NgoSen.app`. Bước này hỏi mật khẩu quản trị viên.

## Cài đặt

Cài đặt nằm trong menu nhập liệu của macOS (biểu tượng bàn phím trên thanh menu), dưới tiêu đề mang tên bộ gõ. Các mục chỉ xuất hiện khi Ngó Sen là bàn phím đang được chọn và con trỏ ở trong một ô nhập của ứng dụng phía trước.

Có ba kiểu gõ, trong đó một kiểu được đánh dấu: Telex, VNI và Telex + VNI.

`Bỏ dấu kiểu mới (oà, uý)`: khi được đánh dấu, dấu thanh được đặt như trong `hoà`, `uý`; khi không được đánh dấu, dấu thanh được đặt như trong `hòa`, `úy`. Mục này được đánh dấu mặc định.

`Tắt trong <tên ứng dụng>`: Ngó Sen ngừng thêm dấu trong ứng dụng phía trước; các phím được gõ nguyên trạng. Dùng mục này khi Ngó Sen hoạt động không đúng trong một ứng dụng. Bấm lại để bật. Cài đặt áp dụng cho toàn bộ ứng dụng, không chỉ một ô nhập.

Thay đổi có hiệu lực từ phím tiếp theo, không cần khởi động lại.

### Dành cho người dùng nâng cao

Danh sách phía sau `Tắt trong` là tùy chọn `PlainApps` của `io.github.ngosen.inputmethod.NgoSen` và cũng có thể được đặt trong Terminal:

```sh
defaults write io.github.ngosen.inputmethod.NgoSen PlainApps -array "dev.warp.Warp-Stable" "com.example.*"
```

Mỗi mục là mã định danh đầy đủ của một ứng dụng. Mục kết thúc bằng `*` khớp với mọi mã định danh bắt đầu như vậy. Mục chỉ có `*` sẽ bị bỏ qua.

Khi bật lại một ứng dụng từ menu, mọi mục khớp với ứng dụng đó đều bị xóa, kể cả mục kết thúc bằng `*`.

Tìm mã định danh của ứng dụng:

```sh
osascript -e 'id of app "Warp"'
```

Xóa danh sách:

```sh
defaults delete io.github.ngosen.inputmethod.NgoSen PlainApps
```

Giấy phép: GPL-3.0.
