# ibus-client-sim — gõ vào engine qua D-Bus, không cần cửa sổ

Client IBus chạy không giao diện. Nó gõ phím vào **engine thật qua D-Bus** và giữ lại chữ engine
commit, nên một lỗi có thể được tái hiện mà không cần cửa sổ, không cần bàn phím của bạn và không
đụng tới `~/.config/ibus-mangrs`.

Bản tiếng Anh: [README-en.md](README-en.md).

Tool có mặt vì lỗi khó nằm ở khoảng giữa engine và ứng dụng: ứng dụng áp dụng chữ của engine **sau**
khi engine gửi, và báo cáo vùng chữ gửi ngược lại có thể cũ hơn nữa. `--lag` làm chậm báo cáo đó đúng
số mili giây được chọn.

## Chạy

`ibus-client-sim` đã được commit ngay cạnh file này, nên bản clone không cần Rust toolchain:

```sh
./run.sh --text "hieenj tieengs quas "            # 60 ms mỗi phím, báo cáo không trễ
./run.sh --text "hieenj " --speed 40 --lag 15     # client báo cáo chậm 15 ms
./run.sh --file ../typing-test/text.txt --speed 40 --lag 30
MANGRS_SIM_MODE=preedit ./run.sh --text "hieenj "
MANGRS_SIM_ATOMIC=1 ./run.sh --text "hieenj "     # bật nút thử nghiệm rewrite
```

Mỗi lượt chạy gõ phím hai lần: một lần ở `--reference` (150 ms, không trễ) và một lần ở `--speed`
với `--lag`, rồi in cả hai chuỗi và trả mã lỗi khác 0 khi chúng khác nhau.

Khi agent chạy trong distrobox, `/usr/lib/ibus-mangrs/` là của **container** — bản engine mà desktop
thật đang dùng nằm ở `/run/host/usr/lib/ibus-mangrs/` và test được y nguyên:

```sh
MANGRS_SIM_ENGINE=/run/host/usr/lib/ibus-mangrs/ibus-engine-mangrs \
    ./run.sh --text "hieenj " --speed 40 --lag 30
```

Sau khi sửa `src/main.rs`, build lại (lệnh này thay luôn binary đã commit):

```sh
cargo build --release && cp target/release/ibus-client-sim ibus-client-sim && strip ibus-client-sim
```

Binary đã commit được build trên Arch Linux và link glibc động: trên distro khác, trong container
hoặc với libc khác thì build lại tại chỗ thay vì dùng bản copy.

## Cần gì

- `dbus-run-session` và `dbus-send` (đi kèm gói `dbus`).
- Một binary engine: tìm lần lượt `target/release`, `target/debug`, `/usr/lib/ibus-mangrs/`, rồi
  `ibus-engine-mangrs` trên `PATH`. Ghi đè bằng `MANGRS_SIM_ENGINE=/đường/dẫn/tới/binary`.
- Ghi đè binary client bằng `MANGRS_SIM_BIN=/đường/dẫn`.
- `bwrap` (bubblewrap) khi máy có `/dev/uinput`. Không có `bwrap` thì tool **từ chối chạy** thay vì
  liều bấm phím vào phiên thật. Máy không có `/dev/uinput` thì chạy trần, không cần gì thêm.

## An toàn

- Engine chạy qua `no-uinput.sh` (`bwrap --bind / / --dev /dev`), nên bên trong **không có**
  `/dev/uinput`: test không bao giờ bấm được phím thật vào phiên của bạn.
- `WAYLAND_DISPLAY` và `DISPLAY` bị xoá khỏi môi trường engine: không backend bơm phím nào dựng được.
- Bus riêng, `XDG_CONFIG_HOME`/`XDG_CACHE_HOME` riêng, không ghi gì ra ngoài thư mục tạm. Engine bị
  kill khi lượt chạy kết thúc.
- Dùng `unshare -rm` thay `bwrap` thì **không được**: trong user namespace lời gọi D-Bus của engine
  không nhận được trả lời (`NoReply`), engine không đăng ký được.

## Nó làm gì

- Dựng một `dbus-run-session` riêng, một config mới trong thư mục tạm và binary engine, rồi nói
  chuyện trực tiếp với `org.freedesktop.IBus.mangrs` tại `/org/freedesktop/IBus/Engine/1` (daemon
  của bản IBus trên máy này không xuất object nào, nên không có gì ở giữa để nói).
- Gửi cả press và release của mọi phím (`ProcessKeyEvent`).
- Làm đúng việc của ứng dụng: phím nào engine trả `false` thì client tự gõ.
- Áp `CommitText`, `DeleteSurroundingText` và `ForwardKeyEvent` vào buffer của mình, rồi báo buffer
  đó lại qua `SetSurroundingText` — trễ `--lag`.

## Gỡ lỗi một lượt chạy

- `MANGRS_SIM_DEBUG=1` — mọi lời gọi, mọi phím, mọi tín hiệu engine gửi.
- `MANGRS_SIM_LOG=true` — bật log debug của chính engine (`debug_log`, `debug_log_keys`,
  `debug_log_text`).
- `MANGRS_SIM_KEEP=1` — giữ thư mục tạm (config, log engine, `debug.log`) và in đường dẫn.
- `MANGRS_SIM_MONITOR=1` — chạy thêm `dbus-monitor` ghi vào `monitor.txt` (đây là cách phát hiện lỗi
  tham số bị đóng gói thành một struct của chính tool).

## Giới hạn đã biết

- Không uinput và không compositor, nên các đường bấm phím thật không chạy được: engine trả lời
  `del mode=forward why=no_backend` và nhờ client tự bấm `Backspace` (`ForwardKeyEvent`), client ở
  đây làm đúng như vậy. Tool phủ phần giao thức và xử lý chữ cuối đường, không phủ phần transport —
  từ nào mà bản rewrite cần commit gõ bằng phím (đường uinput) thì vẫn chỉ có test in-process phủ.
- Client chỉ có một buffer chữ tại con trỏ; ứng dụng báo chậm, nuốt lệnh xoá hay bị ép mode bởi app
  rule chỉ được mô phỏng qua `--lag` và config mà lượt chạy ghi ra.
