# Ngó Sen cho macOS

Bộ gõ tiếng Việt Ngó Sen bản macOS. Đang xây dựng, chưa có bản dùng được.

Lõi gõ dùng chung với [Ngó Sen trên Linux](https://github.com/ngosen/ngosen) và
[Windows](https://github.com/ngosen/wingosen).

## Gõ không dấu trong ứng dụng đã chọn

Dùng cách này khi Ngó Sen hoạt động không đúng trong một ứng dụng. Các phím sẽ được giữ nguyên, không thêm dấu tiếng Việt.

Đặt danh sách ứng dụng trong Terminal:

```sh
defaults write io.github.ngosen.inputmethod.NgoSenDev PlainApps -array "dev.warp.Warp-Stable" "com.example.*"
```

Mỗi mục là mã định danh đầy đủ của một ứng dụng. Mục kết thúc bằng `*` khớp với mọi mã định danh bắt đầu như vậy. Mục chỉ có `*` sẽ bị bỏ qua.

Tìm mã định danh của ứng dụng:

```sh
osascript -e 'id of app "Warp"'
```

Xóa danh sách:

```sh
defaults delete io.github.ngosen.inputmethod.NgoSenDev PlainApps
```

Thay đổi có hiệu lực từ phím tiếp theo, không cần khởi động lại. Danh sách áp dụng cho toàn bộ ứng dụng, không thể chỉ áp dụng cho một ô nhập.

Giấy phép: GPL-3.0.
