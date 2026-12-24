# Ngó Sen cho macOS

Bộ gõ tiếng Việt Ngó Sen bản macOS. Đang xây dựng, chưa có bản dùng được.

Lõi gõ dùng chung với [Ngó Sen trên Linux](https://github.com/ngosen/ngosen) và
[Windows](https://github.com/ngosen/wingosen).

## Cài đặt

Cài đặt nằm trong menu nhập liệu của macOS (biểu tượng bàn phím trên thanh menu), dưới tiêu đề mang tên bộ gõ. Các mục chỉ xuất hiện khi Ngó Sen là bàn phím đang được chọn và con trỏ ở trong một ô nhập của ứng dụng phía trước.

Có ba kiểu gõ, trong đó một kiểu được đánh dấu: Telex, VNI và Telex + VNI.

`Bỏ dấu kiểu mới (oà, uý)`: khi được đánh dấu, dấu thanh được đặt như trong `hoà`, `uý`; khi không được đánh dấu, dấu thanh được đặt như trong `hòa`, `úy`. Mục này được đánh dấu mặc định.

`Tắt trong <tên ứng dụng>`: Ngó Sen ngừng thêm dấu trong ứng dụng phía trước; các phím được gõ nguyên trạng. Dùng mục này khi Ngó Sen hoạt động không đúng trong một ứng dụng. Bấm lại để bật. Cài đặt áp dụng cho toàn bộ ứng dụng, không chỉ một ô nhập.

Thay đổi có hiệu lực từ phím tiếp theo, không cần khởi động lại.

### Dành cho người dùng nâng cao

Danh sách phía sau `Tắt trong` là tùy chọn `PlainApps` của `io.github.ngosen.inputmethod.NgoSenDev` và cũng có thể được đặt trong Terminal:

```sh
defaults write io.github.ngosen.inputmethod.NgoSenDev PlainApps -array "dev.warp.Warp-Stable" "com.example.*"
```

Mỗi mục là mã định danh đầy đủ của một ứng dụng. Mục kết thúc bằng `*` khớp với mọi mã định danh bắt đầu như vậy. Mục chỉ có `*` sẽ bị bỏ qua.

Khi bật lại một ứng dụng từ menu, mọi mục khớp với ứng dụng đó đều bị xóa, kể cả mục kết thúc bằng `*`.

Tìm mã định danh của ứng dụng:

```sh
osascript -e 'id of app "Warp"'
```

Xóa danh sách:

```sh
defaults delete io.github.ngosen.inputmethod.NgoSenDev PlainApps
```

Giấy phép: GPL-3.0.
