# Kiến trúc — MăngRS

**Tiếng Việt** | [English](ARCHITECTURE-en.md)

Tài liệu này tả cách engine được ghép lại, để người muốn đọc hoặc sửa code biết nên vào tệp nào.
Hành vi người dùng thấy nằm ở [FEATURES-vi.md](FEATURES-vi.md); ranh giới tin cậy ở
[SECURITY.md](../SECURITY.md); cách gửi thay đổi ở [CONTRIBUTING.md](../CONTRIBUTING.md).

## Một engine IBus là gì

`ibus-daemon` chạy `ibus-engine-mangrs` như một tiến trình con của người dùng. Tiến trình đó nhận
tên trên bus là `org.freedesktop.IBus.mangrs` và đăng ký engine tên `ibus-mangrs` (khớp với
`data/system/mangrs.xml`). Ba tên này phải giống nhau, nếu không daemon sẽ không bao giờ khởi chạy
engine và không có lỗi nào hiện ra.

Cửa sổ cài đặt nằm trong **cùng** binary: `ibus-engine-mangrs -gui` mở cửa sổ GTK4 thay vì chạy
engine.

## Ba tầng

```
server/            D-Bus và giao thức IBus
  └─ engine/       máy trạng thái, không có kiểu dữ liệu D-Bus → phát ra Action
       └─ bamboo_wrapper.rs    điểm chạm duy nhất tới bamboo-core → Outcome
```

- **`server/`** là chỗ duy nhất biết IBus: nhận sự kiện phím, đọc và ghi preedit, gửi
  `DeleteSurroundingText`, bơm phím, đọc tên ứng dụng đang focus, và làm mới cấu hình khi tệp đổi.
- **`engine/`** quyết định nghĩa là "gõ phím này thì thành chữ gì". Nó không gọi D-Bus, không mở tệp
  người dùng, không bơm phím — chỉ trả về `Action`. Nhờ vậy toàn bộ logic gõ test được mà không cần
  daemon (912 golden case chạy qua đúng đường này).
- **`bamboo_wrapper.rs`** là module duy nhất chạm [`bamboo-core`](https://crates.io/crates/bamboo-core).
  Nó tự tính phần chênh lệch bằng cách so với đầu ra lần trước của chính nó, không tin delta mà
  bamboo trả về.

## Luồng một phím

```
sự kiện D-Bus
  → lọc phím, kiểm tra cấu hình có đổi không
  → phím tắt xoay vòng (nếu khớp thì dừng ở đây)
  → Engine::process_char
       → key_mode(): chọn chế độ hiệu lực rồi khoá nó cho cả từ
       → verify_surrounding(): đối chiếu chữ app báo với phần đuôi đang tin
       → bamboo_wrapper → Outcome { Edit, Finish, PassThrough }
  → Action
  → server gửi signal: CommitText, UpdatePreeditText, HidePreedit,
    DeleteSurroundingText, InjectBackspaces, RewriteByBackspace, CommitNow, ForwardBackspaces
```

Chế độ hiệu lực được chọn **một lần cho mỗi từ** rồi giữ nguyên tới hết từ, nên đổi cửa sổ giữa
chừng không làm từ đang gõ đổi cách xử lý.

## Năm chế độ, năm hợp đồng

| Chế độ | Hợp đồng | Cần gì | Thiếu thì sao |
|---|---|---|---|
| Underline (`preedit`, mặc định) | chữ hiện ngay tại con trỏ có gạch chân, hết từ thì vào văn bản | client nhận preedit | rơi về Surrounding |
| Surrounding (`surrounding`) | mỗi phím vào ngay; phần đuôi viết lại bằng `DeleteSurroundingText`, đối chiếu với chữ app báo | một transport xoá chạy được | tự chọn: báo cáo ST, bơm phím, hoặc phím Backspace gửi tiếp |
| Flow (`flow`) | phím thêm thuần đi thẳng; phím đổi dấu áp dụng ngay thành mini-burst; hết từ thì chốt | một backend bơm phím | rơi về Forward Backspace |
| Forward Backspace (`forwardbackspace`) | mỗi phím vào ngay; phần xoá đi bằng phím Backspace gửi qua IBus | chỉ IBus | không rơi về đâu |
| OFF (`off`) | tắt xử lý tiếng Việt | — | — |

## Transport chèn phím

Các chế độ cần "nhấn phím thật" dùng chung một trait `BackendOps`, và **cả bốn** backend bị giới hạn
trong cùng một whitelist: **chỉ Backspace và Delete**. Chữ không bao giờ đi qua bơm phím.

| Backend | Dùng ở đâu |
|---|---|
| `/dev/uinput` | mọi nơi; là đường dự phòng phổ quát |
| XTest | phiên X11 (Xorg) |
| `zwp_virtual_keyboard_v1` | Hyprland và compositor wlroots |
| libei (qua mutter hoặc qua `xdg-desktop-portal` `RemoteDesktop`) | Wayland khi compositor cho phép |

Backend được chọn một lần cho mỗi phiên; nếu cái đầu không dùng được thì thử cái tiếp theo và ghi
lại lý do vào nhật ký.

## Cây thư mục

```
src/
├── server/        D-Bus, message filter, menu panel, phím tắt, chọn app, hot-reload
├── transport/     trait BackendOps và bốn backend chèn phím
├── engine/        máy trạng thái: mod.rs (trạng thái, chọn chế độ), process.rs (đường phím),
│                  surrounding.rs (báo cáo ST), retone.rs, scoring.rs, adaptive.rs
├── gui/           cửa sổ GTK4 (feature "gui"): 13 trang, editor menu, editor luật, picker
├── bamboo_wrapper.rs   điểm chạm duy nhất tới bamboo-core
├── config.rs      config.toml, dùng chung cho engine và GUI, có bước migrate
├── appname.rs     tên ứng dụng để viết luật; app_tuning.rs  ghi đè theo app
├── macros.rs      macros.toml      emoji.rs  emoji dựng sẵn + emoji.toml của người dùng
├── predict.rs     model n-gram mmap   suggest.rs  bảng gợi ý và cache dựng hàng
├── learn.rs       cá nhân hoá theo lần chọn gợi ý
├── debug_log.rs   nhật ký ba mức ở ~/.cache/ibus-mangrs/debug.log
└── golden.rs      912 golden case chạy qua engine thật (chỉ trong test)
```

## Bốn quy ước định hình code

1. **Engine không biết D-Bus.** Mọi thứ cần giao thức nằm ở `server/`; `engine/` chỉ phát `Action`.
   Đổi lại, test không cần daemon và không cần phiên đồ hoạ.
2. **Không panic trên đường gõ.** Một panic ở engine làm hỏng việc gõ của cả desktop chứ không chỉ
   một ứng dụng, nên `unwrap`/`expect` bị cấm ngoài test.
3. **Cấu hình nóng.** `config.toml` được đọc lại trong khoảng một giây, từ ba đường: đường phím,
   vòng chờ khi rảnh, và lúc đổi cửa sổ. Cả ba đi qua một cửa duy nhất, nên không có chuyện nạp hai
   lần cho một lần sửa.
4. **Nhật ký có ba mức.** Mức mặc định chỉ ghi quyết định (con trỏ, độ dài, kiểu xoá) và không bao
   giờ ghi chữ đã gõ; hai mức còn lại dành cho người tự nguyện bật khi gỡ lỗi. Mỗi dòng mở đầu bằng
   một tag ngắn (`st`, `ins`, `del`, `buf`, `key`, `ctx`, `cfg`, `ext`), dòng lỗi mang `ok=0`, dòng
   lặp liền nhau được gộp kèm `rep=N`.

## Đọc tiếp

- [FEATURES-vi.md](FEATURES-vi.md) — hành vi người dùng thấy của từng tính năng.
- [SECURITY.md](../SECURITY.md) — engine được phép làm gì và vì sao.
- [CONTRIBUTING.md](../CONTRIBUTING.md) — dựng, chạy gate, gửi pull request.
