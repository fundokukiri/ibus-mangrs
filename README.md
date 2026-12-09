<p align="center">
  <img src="data/icons/logo.png" alt="Logo MăngRS" width="320">
</p>

<h1 align="center">MăngRS</h1>

<p align="center">
  <a href="https://github.com/fundokukiri/ibus-mangrs/releases/latest"><img src="https://img.shields.io/github/v/release/fundokukiri/ibus-mangrs?label=release&color=teal" alt="Bản phát hành mới nhất"></a>
  <a href="https://github.com/fundokukiri/ibus-mangrs/actions/workflows/test.yml"><img src="https://img.shields.io/github/actions/workflow/status/fundokukiri/ibus-mangrs/test.yml?label=CI" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fundokukiri/ibus-mangrs?color=blue" alt="Giấy phép GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platform-GNOME%20%C2%B7%20Wayland-informational" alt="GNOME trên Wayland">
</p>

**Tiếng Việt** | [English](docs/README-en.md)

Bộ gõ tiếng Việt cho **IBus**, viết bằng **Rust** trên nền
[`bamboo-core`](https://crates.io/crates/bamboo-core).

9 kiểu gõ · 11 bảng mã · 5 chế độ hiển thị · cửa sổ cài đặt GTK4 · gõ tắt · bảng chọn emoji tại con
trỏ · luật riêng cho từng ứng dụng.

Tệp này lo phần cài đặt và xử lý sự cố. Toàn bộ tính năng và cách dùng nằm ở
**[FEATURES-vi.md](docs/FEATURES-vi.md)**.

## Mục lục

- [Yêu cầu](#yêu-cầu) · [Cài đặt](#cài-đặt) · [Sau khi cài](#sau-khi-cài)
- [Bật bộ gõ](#bật-bộ-gõ) · [Tệp cấu hình](#tệp-cấu-hình)
- [Xử lý sự cố](#xử-lý-sự-cố) · [Gửi báo lỗi](#gửi-báo-lỗi)
- [Đóng góp](#đóng-góp) · [Tài liệu](#tài-liệu) · [Ghi công](#ghi-công) · [Giấy phép](#giấy-phép)

## Yêu cầu

| Thành phần | Tối thiểu | Ghi chú |
|---|---|---|
| IBus | 1.5 | Phải là bộ quản lý nguồn nhập của hệ thống (GNOME mặc định đã vậy) |
| GTK 4 | 4.10 | Chỉ cần cho cửa sổ cài đặt; Ubuntu 22.04 có 4.6 nên chưa dùng được |
| libadwaita | 1.5 | Như trên |
| Kernel | có `uinput` | Để nhấn phím thật ở các chế độ cần chèn trực tiếp |
| Rust | stable | Chỉ cần khi biên dịch từ mã nguồn |

Trình cài một dòng tự nhận diện distro (apt / pacman / dnf / zypper) và cài phần thiếu.

**Đã chạy thật:** Arch Linux, IBus 1.5.35, GNOME, Wayland. **Chưa chạy trên X11 (Xorg)** — báo lỗi
trên X11 là thông tin mới, không phải hồi quy. Báo cáo từ các distro khác đều được đọc.

## Cài đặt

### Một dòng lệnh

Cách nhanh nhất, không cần Rust: script lấy **gói đã biên dịch** của bản phát hành mới nhất (`.deb`,
`.rpm`, hoặc tarball cho Arch), kiểm SHA-256 rồi cài. Distro không có gói thì script tự chuyển sang
biên dịch từ mã nguồn; thêm `--source` để ép biên dịch, `--demo` để chạy thử mà không đụng vào máy.

Có `curl`:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

Máy không có `curl`:

```sh
wget -qO- https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

Script cần `curl` (hoặc `wget`) và `sudo`. Nó cấp quyền `/dev/uinput` bằng ACL của phiên đăng nhập
(không thêm bạn vào nhóm nào), nạp module `uinput` ngay và cho tự nạp mỗi lần khởi động, rồi gỡ các
gói chỉ dùng để biên dịch. Chạy lại nhiều lần không cài đúp.

Chạy thẳng script từ mạng nghĩa là chạy code của người khác — không yên tâm thì đọc script trước.

Gỡ sạch:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/uninstall.sh | sh
```

Đặt `PURGE_CONFIG=1` trước lệnh để xoá luôn `~/.config/ibus-mangrs`; mặc định cấu hình được giữ
nguyên. `--demo` cho xem quá trình gỡ mà không xoá gì.

### Gói cài sẵn

Mỗi bản phát hành có gói biên dịch sẵn cho x86_64:

| Gói | Dùng cho |
|---|---|
| `ibus-mangrs_<bản>_amd64.deb` | Ubuntu 24.04 trở lên, Debian 13 trở lên |
| `ibus-mangrs_<bản>.bookworm_amd64.deb` | Debian 12, **chỉ engine** (không có cửa sổ cài đặt) |
| `ibus-mangrs-<bản>-1.x86_64.rpm` | Fedora 41 trở lên |
| `ibus-mangrs-v<bản>-x86_64-linux.tar.gz` | Distro khác, cài bằng `scripts/install.sh` |

Ubuntu / Debian:

```sh
sudo apt install ./ibus-mangrs_1.3.6_amd64.deb
```

Fedora:

```sh
sudo dnf install ./ibus-mangrs-1.3.6-1.x86_64.rpm
```

Sau đó, ở cả hai trường hợp:

```sh
ibus restart
```

Gói khai báo phiên bản tối thiểu của glibc, GTK và libadwaita, nên trên bản cũ hơn nó từ chối cài
thay vì cài rồi không chạy. Gói đã lo phần đăng ký IBus, icon, mục ứng dụng và quyền `/dev/uinput`
(udev rule + nạp module).

**Debian 12** chỉ có bản engine: Debian 12 giữ glibc 2.36 và libadwaita 1.2, không đủ cho cửa sổ
GTK4, nên bản này không có giao diện — chỉnh bằng `~/.config/ibus-mangrs/config.toml`.

Gói **không** kèm model gợi ý từ (96 MB). Engine vẫn gõ bình thường; muốn có gợi ý thì tải model
trong cửa sổ cài đặt — xem [Sau khi cài](#sau-khi-cài).

### Từ mã nguồn

Cài gói phụ thuộc theo distro:

**Arch / Manjaro / EndeavourOS**

```sh
sudo pacman -S --needed gcc pkgconf ibus dbus gtk4 libadwaita desktop-file-utils
```

**Debian / Ubuntu / Mint / Pop!_OS**

```sh
sudo apt install gcc libc6-dev pkg-config ibus libdbus-1-dev libgtk-4-dev libadwaita-1-dev desktop-file-utils
```

**Fedora / RHEL / CentOS**

```sh
sudo dnf install gcc pkgconf-pkg-config ibus dbus-devel gtk4-devel libadwaita-devel desktop-file-utils
```

**openSUSE**

```sh
sudo zypper install gcc pkg-config ibus dbus-1-devel gtk4-devel libadwaita-devel desktop-file-utils
```

**Rust** (mọi distro)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Rồi build và cài:

```sh
git clone --recurse-submodules https://github.com/fundokukiri/ibus-mangrs.git
cd ibus-mangrs
cargo build --release --features gui
sudo ./scripts/install.sh
ibus restart
```

`install.sh` chép engine vào `/usr/lib/ibus-mangrs/`, đăng ký component với IBus, cài udev rule và
**gỡ bạn khỏi nhóm `input`** nếu bản cũ đã thêm (hiệu lực từ lần đăng nhập sau). Trên Arch, cách gọn
hơn là `makepkg -si`. Gỡ bằng `sudo ./scripts/uninstall.sh` (giữ nguyên cấu hình); script cũng gỡ
extension theo dõi focus `mangrs-focus@fundokukiri` nếu bạn đã cài từ cửa sổ cài đặt.

`data/model` là submodule trỏ sang repo model riêng, nên clone cần `--recurse-submodules`. Thiếu
submodule thì lệnh build vẫn chạy, chỉ mất phần gợi ý từ.

## Sau khi cài

### Tải model gợi ý từ

Engine chạy được ngay khi chưa có model; khi đó bảng gợi ý chỉ còn emoji theo từ khoá. Gợi ý từ
tiếng Việt và tiếng Anh cần model khoảng 100 MB, và cửa sổ cài đặt tải giúp:

- Bật **Gợi ý từ khi gõ**: nếu chưa có model, cửa sổ hỏi rồi tải, có thanh tiến trình và huỷ được.
- Hoặc bấm **Tải về** ở hàng *Model gợi ý từ* trong trang **Gỡ lỗi**.

Việc tải không cần root và không ghi gì vào `/usr/share`: model nằm ở
`~/.config/ibus-mangrs/model/mangrs-ngram-v1.1.bin`. Thư mục giữ được nhiều phiên bản — engine dùng
bản có số phiên bản cao nhất (`v1.10` thắng `v1.9`) và không xoá bản cũ.
`MANGRS_MODEL_PATH=/đường/dẫn/model.bin` ép engine dùng một tệp khác, tiện khi thử nghiệm.

`uninstall.sh` để nguyên model và `~/.config/ibus-mangrs`.

### Cập nhật

Cửa sổ cài đặt tự kiểm tra bản mới mỗi giờ một lần khi mở: hàng **Giới thiệu** ở thanh bên hiện chấm
tròn màu cyan khi có bản mới, và tab **Chung** có hàng **Kiểm tra phiên bản mới** với nút **Kiểm tra
ngay**. Bấm **Cập nhật ngay** thì nó tải đúng gói của máy, đối chiếu SHA-256 với `SHA256SUMS` của bản
phát hành rồi mới cài; distro không có gói thì mở trang tải. Cài xong, cửa sổ hỏi có khởi động lại
MăngRS ngay không — đồng ý thì `ibus restart` và cửa sổ mở lại với bản mới.

Cài từ mã nguồn thì cập nhật bằng `git pull` rồi `sudo ./scripts/install.sh`.

### Cấp quyền `/dev/uinput`

Bộ gõ nhấn **phím thật** qua `/dev/uinput` cho những ứng dụng không xoá chữ được qua IBus. Thiếu
quyền ghi thì những ứng dụng đó không gõ được dấu. Quyền đến từ ACL của **phiên đăng nhập** (logind),
không phải từ nhóm.

Tạo `/etc/udev/rules.d/70-uinput.rules` (mẫu có sẵn ở `data/rules/70-uinput.rules`):

```
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", TAG+="uaccess"
```

Nạp module, nạp lại rule, rồi đăng nhập lại một lần (ACL chỉ được cấp khi phiên đang hoạt động):

```sh
sudo modprobe uinput
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
echo uinput | sudo tee /etc/modules-load.d/uinput.conf
getfacl -p /dev/uinput
```

Nhiều distro không tự nạp module `uinput`, và thiếu nó thì chưa có `/dev/uinput`; dòng cuối phải
hiện `user:<bạn>:rw-`.

Nếu bản cũ bảo bạn vào nhóm `input`, hãy ra khỏi nhóm đó (`sudo gpasswd -d $USER input`, rồi đăng
nhập lại): nhóm này đọc được mọi bàn phím của máy. Nếu còn `/etc/udev/rules.d/80-uinput.rules` từ
bản cũ, xoá đi — udev đọc cả hai tệp nên bản cũ vẫn còn hiệu lực. Chi tiết: [SECURITY.md](SECURITY.md).

## Bật bộ gõ

1. `ibus restart` sau mỗi lần cài hoặc nâng cấp binary.
2. **Settings → Keyboard → Input Sources → +** → *Vietnamese* → **MăngRS**, hoặc chạy
   `ibus engine ibus-mangrs`.
3. `Super+Space` đổi giữa các nguồn nhập (phím của GNOME); bánh răng cạnh tên bộ gõ mở cửa sổ cài
   đặt.

## Tệp cấu hình

| Tệp | Nội dung |
|---|---|
| `~/.config/ibus-mangrs/config.toml` | Toàn bộ cài đặt; sửa xong áp dụng sau khoảng 1 giây |
| `~/.config/ibus-mangrs/macros.toml` | Gõ tắt, mỗi dòng `key=nội dung`, có `$TIME` / `$DATE` |
| `~/.config/ibus-mangrs/emoji.toml` | Emoji riêng, dạng `tên = "ký tự"` |
| `~/.cache/ibus-mangrs/debug.log` | Nhật ký gỡ lỗi (khi bật *Chế độ gỡ lỗi*), xoá trắng ở 25 MB |
| `~/.cache/ibus-mangrs/updater.toml` | Mốc lần cuối kiểm tra bản mới |

## Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| Không thấy bộ gõ trong danh sách Input Sources | `ibus write-cache --system` rồi `ibus-daemon -drx`; kiểm tra `/usr/share/ibus/component/mangrs.xml` |
| Vừa cài hoặc nâng cấp mà vẫn như bản cũ | Engine đang chạy vẫn là code cũ: `ibus restart` |
| Không gõ được dấu trong vài ứng dụng (Sublime, app XWayland) | Thiếu quyền `/dev/uinput` — xem [trên](#cấp-quyền-devuinput); kiểm tra bằng `getfacl -p /dev/uinput` |
| Đổi chế độ mà không có tác dụng | Ứng dụng đó đang có luật riêng đè lên chế độ chung — xem [FEATURES-vi.md](docs/FEATURES-vi.md) |
| Ứng dụng XIM (JetBrains) hoặc app X11 khó tính | Thử hai công tắc *Tương thích X11/XIM* ở trang *Tinh chỉnh* |

## Gửi báo lỗi

Báo lỗi gõ cần kèm nhật ký; mô tả bằng lời thường không đủ để tái hiện. Cách nhanh nhất:

1. Mở cửa sổ cài đặt, vào trang **Gỡ lỗi**. Chưa thấy trang này thì bật một trong ba công tắc ghi
   nhật ký ở trang **Cài đặt nâng cao** trước.
2. Gõ lại đúng chỗ bị lỗi vài lần, **giữ nguyên ứng dụng đó**, rồi mở cửa sổ cài đặt.
3. Bấm **Sao chép báo cáo** ở tab **Nhật ký trực tiếp**. Nội dung đã ở dạng Markdown để dán thẳng
   vào issue: kết quả **Kiểm tra nhanh** (`[OK]` / `[CẦN CHÚ Ý]` cho engine, extension, phiên, cách
   chèn, bản mới), các hàng môi trường, những mục `config.toml` khác mặc định, và 100 dòng nhật ký
   cuối.
4. Dán vào biểu mẫu <https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml>.

Cần gửi nhiều hơn 100 dòng thì đính kèm `~/.cache/ibus-mangrs/debug.log`, thêm
`journalctl --user -b | grep -i mangrs`.

Chưa chắc là lỗi, hoặc muốn bàn một đề xuất trước:
<https://github.com/fundokukiri/ibus-mangrs/discussions>.

Điều nên biết trước khi gửi:

- Mặc định nhật ký **không ghi nội dung bạn gõ**, chỉ ghi quyết định: con trỏ, độ dài, kiểu xoá.
  Công tắc *Ẩn nội dung gõ và macro khi sao chép* (mặc định bật) thay chữ đã gõ bằng `***`.
- Nếu tự bật mức ghi nội dung gõ để tái hiện lỗi, đừng dán nội dung nhạy cảm: ở mức đó nhật ký ghi
  nguyên văn những gì đã gõ trong ô đang focus.
- Ghi nhật ký là ghi từng phím, nên tắt lại khi không cần (trang *Cài đặt nâng cao*, mục *Chế độ gỡ
  lỗi*).
- Tự đọc nhật ký: mỗi dòng mở đầu bằng `<mili-giây> <tag> <trường>=<giá trị>`; dòng lỗi mang `ok=0`,
  nên `grep ' ok=0'` ra mọi lỗi, `grep ' del '` ra đường xoá chữ, `grep 'ctx focus'` ra chuyện đổi
  cửa sổ. Dòng lặp liên tiếp được giữ một lần kèm `rep=<số lần>`.

## Đóng góp

Báo lỗi, đề xuất tính năng và pull request đều được chào đón:

- Cách gửi, môi trường dựng thử và gate phải chạy trước khi gửi PR: [CONTRIBUTING.md](CONTRIBUTING.md).
- Quy tắc trao đổi ở dự án: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Lỗ hổng bảo mật: [SECURITY.md](SECURITY.md) — đừng mở issue công khai.

## Tài liệu

- [FEATURES-vi.md](docs/FEATURES-vi.md) — toàn bộ tính năng, 5 chế độ hiển thị, hướng dẫn từng phần.
- [README-en.md](docs/README-en.md) — English readme.
- [SECURITY.md](SECURITY.md) — ranh giới tin cậy, rủi ro còn lại, cách kiểm tra và thu hồi quyền
  ([bản tiếng Anh](docs/SECURITY-en.md)).
- [Bản phát hành](https://github.com/fundokukiri/ibus-mangrs/releases) — thay đổi của từng bản, kèm
  gói cài và `SHA256SUMS`.
- Luật cho Chrome/Firefox trên GNOME Wayland cần GNOME Shell extension kèm theo — xem
  `data/extension/README.md`.

## Ghi công

- [**IBus Bamboo**](https://github.com/BambooEngine/ibus-bamboo) — Bản quyền (C) 2018 Luong Thanh Lam, [GPL-3.0](https://github.com/bambooengine/ibus-bamboo?tab=GPL-3.0-1-ov-file).
- [**bamboo-core (Rust)**](https://github.com/bamboo-vi/bamboo-core) — thư viện thuật toán gõ tiếng Việt, [MIT](https://github.com/bamboo-vi/bamboo-core?tab=MIT-1-ov-file).
- [**bamboo-core (Go)**](https://github.com/BambooEngine/bamboo-core) — Bản quyền (C) 2018 Luong Thanh Lam, [MIT](https://github.com/BambooEngine/bamboo-core?tab=MIT-1-ov-file).
- [**fcitx5-lotus**](https://github.com/LotusInputMethod/fcitx5-lotus) — Bản quyền (C) 2025 Võ Ngô Hoàng Thành, 2026 Nguyễn Hoàng Kỳ, [GPL-3.0](https://github.com/LotusInputMethod/fcitx5-lotus?tab=GPL-3.0-1-ov-file).

## Giấy phép

MăngRS phát hành theo **GNU General Public License v3.0** — toàn văn ở [LICENSE](LICENSE). Văn bản
pháp lý giữ nguyên tiếng Anh:

```
MăngRS is free software: you can redistribute it and/or modify it under the terms
of the GNU General Public License as published by the Free Software Foundation,
either version 3 of the License, or (at your option) any later version.

MăngRS is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A
PARTICULAR PURPOSE. See the GNU General Public License for more details.

You should have received a copy of the GNU General Public License along with
MăngRS. If not, see <https://www.gnu.org/licenses/>.
```
