# Kiến trúc MăngRS

**Tiếng Việt** | [English](ARCHITECTURE-en.md)

Tài liệu này tả cách bộ gõ được ghép lại, để người muốn đọc hoặc sửa code biết nên mở tệp nào. Hành
vi người dùng thấy nằm ở [FEATURES-vi.md](FEATURES-vi.md), ranh giới tin cậy ở
[SECURITY.md](../SECURITY.md), cách gửi thay đổi ở [CONTRIBUTING.md](../CONTRIBUTING.md).

## Một bộ gõ IBus là gì

ibus-daemon chạy ibus-engine-mangrs như một tiến trình con của người dùng. Tiến trình đó nhận tên
trên bus là org.freedesktop.IBus.mangrs và đăng ký engine tên ibus-mangrs, khớp với
data/system/mangrs.xml. Ba tên này phải giống nhau, nếu không daemon sẽ không khởi chạy bộ gõ và
cũng không báo lỗi.

Cửa sổ cài đặt nằm trong cùng tệp thực thi: chạy ibus-engine-mangrs -gui thì mở cửa sổ GTK4 thay vì
chạy bộ gõ.

## Ba tầng

```
server/            D-Bus và giao thức IBus
  └─ engine/       máy trạng thái, không có kiểu dữ liệu D-Bus, phát ra Action
       └─ bamboo_wrapper.rs    điểm chạm duy nhất tới bamboo-core, trả về Outcome
```

Tầng server là chỗ duy nhất biết IBus: nhận sự kiện phím, đọc và ghi preedit, gửi
DeleteSurroundingText, bơm phím, đọc tên ứng dụng đang focus, và làm mới cấu hình khi tệp đổi.

Tầng engine quyết định nghĩa là gõ phím này thì thành chữ gì. Nó không gọi D-Bus, không mở tệp của
người dùng, không bơm phím, chỉ trả về Action. Nhờ vậy toàn bộ logic gõ test được mà không cần
daemon, và 912 golden case chạy qua đúng đường đó.

bamboo_wrapper.rs là module duy nhất chạm bamboo-core. Nó tự tính phần chênh lệch bằng cách so với
đầu ra lần trước của chính nó, không tin delta mà bamboo trả về.

## Luồng một phím

```
sự kiện D-Bus
  → lọc phím, kiểm tra cấu hình có đổi không
  → phím tắt xoay vòng, khớp thì dừng ở đây
  → Engine::process_char
       → key_mode(): chọn chế độ hiệu lực rồi khoá nó cho cả từ
       → verify_surrounding(): đối chiếu chữ app báo với phần đuôi đang tin
       → bamboo_wrapper, rồi Outcome (Edit, Finish, PassThrough)
  → Action
  → server gửi signal: CommitText, UpdatePreeditText, HidePreedit,
    DeleteSurroundingText, InjectBackspaces, RewriteByBackspace, CommitNow, ForwardBackspaces
```

Chế độ hiệu lực được chọn một lần cho mỗi từ rồi giữ tới hết từ, nên đổi cửa sổ giữa chừng không
làm từ đang gõ đổi cách xử lý.

## Năm chế độ, năm hợp đồng

| Chế độ | Hợp đồng | Cần gì | Thiếu thì sao |
|---|---|---|---|
| Underline (preedit, mặc định) | chữ hiện ngay tại con trỏ có gạch chân, hết từ thì vào văn bản | client nhận preedit | rơi về Surrounding |
| Surrounding (surrounding) | mỗi phím vào ngay, phần đuôi viết lại bằng DeleteSurroundingText, đối chiếu với chữ app báo | một transport xoá chạy được | tự chọn: báo cáo ST, bơm phím, hoặc phím Backspace gửi tiếp |
| Flow (flow) | phím thêm thuần đi thẳng, phím đổi dấu áp dụng ngay thành mini-burst, hết từ thì chốt | một đường chèn phím | rơi về Forward Backspace |
| Forward Backspace (forwardbackspace) | mỗi phím vào ngay, phần xoá đi bằng phím Backspace gửi qua IBus | chỉ IBus | không rơi về đâu |
| OFF (off) | tắt xử lý tiếng Việt | không cần gì | không có |

## Transport chèn phím

Các chế độ cần nhấn phím thật dùng chung một trait tên BackendOps, và cả bốn đường chèn phím bị giới
hạn trong cùng một danh sách trắng: chỉ Backspace và Delete. Chữ không bao giờ đi qua bơm phím.

| Backend | Dùng ở đâu |
|---|---|
| /dev/uinput | mọi nơi, là đường dự phòng phổ quát |
| XTest | phiên X11 (Xorg) |
| zwp_virtual_keyboard_v1 | Hyprland và compositor wlroots |
| libei, qua mutter hoặc qua xdg-desktop-portal RemoteDesktop | Wayland khi compositor cho phép |

Backend được chọn một lần cho mỗi phiên. Cái đầu không dùng được thì thử cái tiếp theo và ghi lý do
vào nhật ký.

## Cây thư mục

```
src/
├── server/        D-Bus, message filter, menu panel, phím tắt, chọn app, hot-reload
├── transport/     trait BackendOps và bốn backend chèn phím
├── engine/        máy trạng thái: mod.rs (trạng thái, chọn chế độ), process.rs (đường phím),
│                  surrounding.rs (báo cáo ST), retone.rs, scoring.rs, adaptive.rs
├── gui/           cửa sổ GTK4 (feature gui): 13 trang, editor menu, editor luật, picker
├── bamboo_wrapper.rs   điểm chạm duy nhất tới bamboo-core
├── config.rs      config.toml, dùng chung cho engine và GUI, có bước migrate
├── appname.rs     tên ứng dụng để viết luật; app_tuning.rs ghi đè theo app
├── macros.rs      macros.toml; emoji.rs emoji dựng sẵn và emoji.toml của người dùng
├── predict.rs     model n-gram mmap; suggest.rs bảng gợi ý và cache dựng hàng
├── learn.rs       cá nhân hoá theo lần chọn gợi ý
├── debug_log.rs   nhật ký ba mức ở ~/.cache/ibus-mangrs/debug.log
└── golden.rs      912 golden case chạy qua bộ gõ thật, chỉ trong test
```

## Bốn quy ước định hình code

**Bộ gõ không biết D-Bus.** Mọi thứ cần giao thức nằm ở tầng server, tầng engine chỉ phát Action. Đổi
lại, test không cần daemon và không cần phiên đồ hoạ.

**Không panic trên đường gõ.** Một panic ở bộ gõ làm hỏng việc gõ của cả màn hình nền chứ không chỉ
một ứng dụng, nên unwrap và expect bị cấm ngoài test.

**Cấu hình nóng.** config.toml được đọc lại trong khoảng một giây, từ ba đường: đường phím, vòng chờ
khi rảnh, và lúc đổi cửa sổ. Cả ba đi qua một cửa duy nhất, nên một lần sửa không thể nạp hai lần.

**Nhật ký có ba mức.** Mức mặc định chỉ ghi quyết định như con trỏ, độ dài, kiểu xoá, và không bao
giờ ghi chữ đã gõ. Hai mức còn lại dành cho người tự nguyện bật khi gỡ lỗi. Mỗi dòng mở đầu bằng một
tag ngắn (st, ins, del, buf, key, ctx, cfg, ext), dòng lỗi mang ok=0, dòng lặp liền nhau được gộp kèm
rep=N.

## Đọc tiếp

[FEATURES-vi.md](FEATURES-vi.md) tả hành vi người dùng thấy của từng tính năng.
[SECURITY.md](../SECURITY.md) nói bộ gõ được phép làm gì và vì sao.
[CONTRIBUTING.md](../CONTRIBUTING.md) nói cách dựng, chạy gate và gửi pull request.
