# Bảo mật

**Tiếng Việt** | [English](docs/SECURITY-en.md)

MăngRS là input engine: nó thấy mọi phím gõ vào ứng dụng và đưa được chữ cùng sự kiện phím vào cửa
sổ đang focus. File này nói nó làm gì với vị trí đó, nó từ chối làm gì, và ranh giới tin cậy ở đâu.

| Câu hỏi | Trả lời |
|---|---|
| Báo lỗ hổng ở đâu | [Private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new), **không** mở issue công khai — chi tiết ở [cuối file](#báo-cáo-lỗ-hổng) |
| Chạy bằng quyền gì | Quyền của tài khoản đang đăng nhập; không root, không setuid |
| Có kết nối mạng không | Engine thì không. Cửa sổ cài đặt làm ba việc HTTPS, chỉ khi bạn dùng |
| Có gửi nội dung bạn gõ đi đâu không | Không. Nhật ký mặc định không ghi nội dung gõ |
| Bơm được phím gì | Chỉ Backspace và Delete; chữ luôn đi qua IBus |

## Ranh giới tin cậy

Ranh giới là **tài khoản người dùng**. Engine do `ibus-daemon` khởi chạy dưới quyền user, không bao
giờ chạy root và không qua binary setuid. Nó không phòng thủ trước mã chạy cùng user, vì mã đó vốn
đã có sẵn những kênh mà không input engine nào chặn được: đăng ký một IBus engine rồi chuyển sang
(`RegisterComponent`, `SetGlobalEngine`), `XTEST`/`XRecord` trên X11, `AT-SPI` trên Wayland, hoặc
sửa `~/.config/ibus-mangrs/*.toml` — engine nạp lại trong khoảng một giây.

## Engine làm được gì

| Hành động | Cơ chế | Giới hạn |
|---|---|---|
| Bơm sự kiện phím | `/dev/uinput`, XTest (X11), giao thức virtual-keyboard của wlroots, hoặc libei — qua API `org.gnome.Mutter.RemoteDesktop` trên GNOME, qua `org.freedesktop.portal.RemoteDesktop` (`ConnectToEIS`) ở compositor chỉ mở portal | Cùng một whitelist cho mọi backend: **chỉ Backspace và Delete**. Chữ không bao giờ đi qua bơm phím, và không lời gọi backend nào gõ được chữ |
| Đưa chữ vào văn bản | IBus `CommitText` | Chỉ input context đang focus |
| Ghi tệp | `~/.config/ibus-mangrs/`, `~/.cache/ibus-mangrs/`, tệp xuất từ cửa sổ cài đặt | Không đụng `/usr`, `/etc`, hay home của người khác |

**libei trên GNOME:** backend EI được đăng ký nhưng không bao giờ tự chọn trên GNOME Wayland (API
của mutter giữ đèn "đang chia sẻ màn hình" sáng và từng làm sập shell) — đường dùng thật là portal,
có hộp thoại xin phép ở lần đầu. `libei.so.1` được nạp lúc chạy; thiếu nó thì engine vẫn build và
chạy bình thường, chỉ backend libei không kích hoạt.

**Cửa sổ cài đặt** là chỗ duy nhất mở kết nối mạng, đúng ba việc và chỉ khi bạn dùng:

| Việc | Gửi đi | Nhận về |
|---|---|---|
| Tải model gợi ý từ | `GET` 96 phần từ `raw.githubusercontent.com/fundokukiri/ibus-mangrs-model` | Tệp model, kiểm đúng 99.999.854 byte rồi mới ghi vào `~/.config/ibus-mangrs/model/` |
| Kiểm tra cập nhật | `GET https://mangrs.fundoku.io.vn/version.json`, tối đa một lần mỗi giờ khi cửa sổ mở (và mỗi lần bấm **Kiểm tra ngay**) | Số phiên bản; không gửi gì ngoài yêu cầu |
| Cài bản mới | `GET` gói cài + `SHA256SUMS` của đúng bản phát hành | Gói cài, **đối chiếu SHA-256 trước khi cài**; lệch là xoá, không chạy |

Không có mã định danh máy, không telemetry, không gửi nội dung bạn gõ. Nhật ký gỡ lỗi
(`debug_log = true`) mặc định tắt và được tạo với quyền `0600`; chỉ mức riêng cho nội dung gõ
(`debug_log_text`) mới có thể chứa những gì bạn gõ.

## Quyền truy cập `/dev/uinput`

Udev rule `70-uinput.rules` gắn tag `uaccess`, và `systemd-logind` cấp ACL cho user của **phiên đang
hoạt động**, thu hồi khi phiên kết thúc. Không dùng nhóm nào.

Bản cài cũ từng thêm user vào nhóm `input` — nhóm đó đọc được mọi `/dev/input/event*`, tức một
keylogger toàn hệ thống sống qua cả màn hình khoá. Installer hiện gỡ membership đó và xoá
`80-uinput.rules` còn sót (udev đọc mọi tệp trong `rules.d`, nên bản cũ sẽ giữ quyền nhóm sống song
song với rule mới). Module `uinput` được nạp ngay khi cài và tự nạp mỗi lần khởi động qua
`/etc/modules-load.d/uinput.conf`; uninstaller chỉ gỡ tệp đó khi nội dung vẫn đúng một chữ `uinput`.

`/dev/uinput` mở lười và thử lại mỗi hai giây khi chưa mở được (logind có thể cấp ACL sau khi engine
khởi động). Không có nó thì Surrounding rơi về xoá qua protocol hoặc phím Backspace gửi tiếp — không
bao giờ fail âm thầm. Trên X11, XTest được thử trước, nên ACL không phải điều kiện để gõ.

## Rủi ro còn lại (đã chấp nhận)

1. **ACL là khả năng theo user, không theo tiến trình**: mọi tiến trình cùng tài khoản đều mở được
   `/dev/uinput` và tạo bàn phím ảo riêng, kể cả chuột.
2. **ACL còn hiệu lực khi phiên bị khoá**, nên phím bơm có thể tới màn hình khoá hoặc ô mật khẩu.
   Engine không làm gì khi không có composition cần viết lại, nhưng khả năng thì tồn tại.
3. **Bơm phím theo focus**: rewrite có pacing vài milli-giây; focus đổi giữa chừng thì phần phím còn
   lại rơi vào cửa sổ mới, nên engine xác nhận client trước khi rewrite và bỏ qua khi không chắc.
4. **Tài khoản bị xâm phạm tức engine bị xâm phạm**: cấu hình, binary và nhật ký đều do user ghi.
5. **X11 không cách ly theo client** (`XTEST`, `XRecord`); phần hardening ở đây chỉ có ý nghĩa trên
   Wayland.

## Tự kiểm tra

```sh
id -nG | tr ' ' '\n' | grep -x input; echo "exit=$?"      # 1 là tốt: không còn ở nhóm input
head -c 1 /dev/input/event0                               # Permission denied
getfacl -p /dev/uinput | grep -E 'user:'                   # phải có user:<bạn>
for f in /sys/class/input/event*/device/name; do
    n=$(cat "$f" 2>/dev/null)
    case "$n" in *mangrs*) cat "${f%name}capabilities/key";; esac
done
# mong đợi: 800000000000 4000 — chỉ bit 14 và 111, tức Backspace và Delete
```

## Thu hồi quyền

```sh
sudo rm /etc/udev/rules.d/70-uinput.rules
sudo rm /etc/modules-load.d/uinput.conf
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
ibus restart
```

Preedit và Forward Backspace không đụng tới thiết bị; thiếu nó, Surrounding rơi về xoá qua protocol
hoặc phím Backspace gửi tiếp, Flow rơi về Forward Backspace — engine vẫn gõ được.

## Báo cáo lỗ hổng

Mở [private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new)
trên repository GitHub thay vì issue công khai. Kèm phiên bản, distro và desktop, chế độ đang dùng,
và một nhật ký với `debug_log = true` (để `debug_log_text` tắt trừ khi báo cáo cần nội dung gõ).
