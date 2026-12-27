<p align="center">
  <img src="data/icons/logo.png" alt="Logo MăngRS" width="280">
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
[bamboo-core](https://crates.io/crates/bamboo-core).

9 kiểu gõ · 11 bảng mã · 5 chế độ hiển thị · cửa sổ cài đặt GTK4 · gõ tắt · emoji · luật theo app ·
gợi ý từ. Tính năng và cách dùng: **[FEATURES-vi.md](docs/FEATURES-vi.md)**.

## Mục lục

[Yêu cầu](#yêu-cầu) · [Cài đặt](#cài-đặt) · [Xử lý sự cố](#xử-lý-sự-cố) · [Báo lỗi](#báo-lỗi) · [Đóng góp](#đóng-góp) · [Tài liệu](#tài-liệu) · [Ghi công](#ghi-công) · [Giấy phép](#giấy-phép)

## Yêu cầu

| Thành phần | Tối thiểu |
|---|---|
| IBus | 1.5 |
| GTK 4 / libadwaita | 4.10 / 1.5 |
| Kernel | có uinput |

## Cài đặt

### Một dòng lệnh

CURL:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

WGET:

```sh
wget -qO- https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

Cần sudo; script cấp quyền /dev/uinput bằng ACL của phiên (không thêm bạn vào nhóm nào) và gỡ các
gói chỉ dùng để biên dịch. Script chạy thẳng từ mạng, tức là chạy code của người khác. Không yên tâm
thì tải về đọc trước.

### Gói cài sẵn

| Gói | Dùng cho |
|---|---|
| ibus-mangrs_1.5.2_amd64.deb | Ubuntu 24.04+, Debian 13+ |
| ibus-mangrs_1.5.2.bookworm_amd64.deb | Debian 12 |
| ibus-mangrs-1.5.2-1.x86_64.rpm | Fedora 41+ |
| ibus-mangrs-v1.5.2-x86_64-linux.tar.gz | Distro khác, cài bằng scripts/install.sh |

Ubuntu / Debian:

```sh
sudo apt install ./ibus-mangrs_1.5.2_amd64.deb
```

Fedora:

```sh
sudo dnf install ./ibus-mangrs-1.5.2-1.x86_64.rpm
```

Sau đó:

```sh
ibus restart
```

Gói khai báo phiên bản tối thiểu của glibc, GTK và libadwaita nên trên bản cũ hơn nó từ chối cài
thay vì cài rồi không chạy. Gói đã làm sẵn việc đăng ký với IBus, icon, mục ứng dụng và quyền
/dev/uinput. Gói **không** kèm model gợi ý từ (~100 MB), xem [Sau khi cài](#sau-khi-cài).

### Từ mã nguồn

Cài thư viện cần thiết theo distro:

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

Chưa có Rust thì cài từ <https://rustup.rs> hoặc:
```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
Cài đặt:
```sh
git clone --recurse-submodules https://github.com/fundokukiri/ibus-mangrs.git
cd ibus-mangrs
cargo build --release --features gui
sudo ./scripts/install.sh
ibus restart
```

## Sau khi cài

**Quyền /dev/uinput.** Bộ gõ nhấn phím thật qua /dev/uinput cho những ứng dụng không xoá chữ được qua IBus; thiếu quyền thì những ứng dụng đó không gõ được dấu. Trình cài và gói đã lo phần này. Làm tay thì
tạo /etc/udev/rules.d/70-uinput.rules (mẫu: data/rules/70-uinput.rules):

```
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", TAG+="uaccess"
```

rồi:

```sh
sudo modprobe uinput
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
echo uinput | sudo tee /etc/modules-load.d/uinput.conf
getfacl -p /dev/uinput
```

Dòng cuối phải hiện `user:<bạn>:rw-`, và phải đăng nhập lại một lần. Nếu bản cũ bảo bạn vào nhóm
input thì ra khỏi nhóm đó. Nhóm này đọc được mọi bàn phím của máy. Chi tiết:
[SECURITY.md](SECURITY.md).

## Bật bộ gõ

1. khởi động lại IBus sau mỗi lần cài hoặc nâng cấp tệp thực thi.
2. **Settings → Keyboard → Input Sources → +** → *Vietnamese* → **MăngRS**, hoặc ibus engine
   ibus-mangrs.
3. Super+Space đổi nguồn nhập (phím của GNOME); bánh răng cạnh tên bộ gõ mở cửa sổ cài đặt.

## Gỡ cài đặt

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/uninstall.sh | sh
```
Thêm PURGE_CONFIG=1 phía trước để xoá luôn ~/.config/ibus-mangrs.

## Tệp cấu hình

| Tệp | Mô tả |
|---|---|
| ~/.config/ibus-mangrs/config.toml | Toàn bộ cài đặt; sửa xong áp dụng sau khoảng 1 giây |
| ~/.config/ibus-mangrs/macros.toml | Gõ tắt, mỗi dòng một khoá bằng cụm từ thay thế, có $TIME / $DATE |
| ~/.config/ibus-mangrs/emoji.toml | Emoji riêng, dạng tên = "ký tự" |
| ~/.cache/ibus-mangrs/debug.log | Nhật ký gỡ lỗi (khi bật *Chế độ gỡ lỗi*), xoá hết khi quá 25 MB |
| ~/.cache/ibus-mangrs/updater.toml | Mốc lần cuối kiểm tra bản mới |

## Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| Không thấy bộ gõ trong Input Sources | ibus write-cache --system rồi ibus-daemon -drx; kiểm tra /usr/share/ibus/component/mangrs.xml |
| Vừa cài hoặc nâng cấp mà vẫn như bản cũ | Bộ gõ đang chạy vẫn là bản cũ: ibus restart |
| Không gõ được dấu trong vài ứng dụng (Sublime, app XWayland) | Thiếu quyền /dev/uinput; kiểm tra bằng getfacl -p /dev/uinput |
| Đổi chế độ mà không có tác dụng | Ứng dụng đó có luật riêng ghi đè chế độ chung, xem [FEATURES-vi.md](docs/FEATURES-vi.md) |
| Ứng dụng XIM (JetBrains) hoặc ứng dụng X11 khó tính | Thử hai công tắc *Tương thích X11/XIM* ở trang *Tùy chỉnh gõ* |

## Báo lỗi

Báo lỗi gõ cần kèm nhật ký; mô tả bằng lời thường không đủ để tái hiện lỗi.

1. Mở cửa sổ cài đặt → trang **Gỡ lỗi**. Chưa thấy thì bật một trong ba công tắc ghi nhật ký ở trang
   **Cài đặt nâng cao**.
2. Gõ lại đúng chỗ lỗi vài lần, **giữ nguyên ứng dụng đó**, rồi mở cửa sổ cài đặt.
3. Bấm **Sao chép báo cáo** ở tab **Nhật ký trực tiếp**. Báo cáo đã ở dạng Markdown, gồm kết quả **Kiểm
   tra nhanh**, môi trường, những mục config.toml khác mặc định và 100 dòng nhật ký cuối.
4. Dán vào biểu mẫu
   <https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml>.

Mặc định nhật ký **không ghi chữ bạn gõ**, và nút hình con mắt che chữ đã gõ bằng ***. Nếu bạn tự
bật mức ghi chữ đã gõ, đừng dán thông tin nhạy cảm. Cần gửi dài hơn thì đính kèm
~/.cache/ibus-mangrs/debug.log và `journalctl --user -b | grep -i mangrs`.

Chưa chắc là lỗi, hoặc muốn bàn đề xuất trước:
<https://github.com/fundokukiri/ibus-mangrs/discussions>.

## Đóng góp

- Cách dựng bản thử, chạy bộ kiểm tra và gửi pull request: [CONTRIBUTING.md](CONTRIBUTING.md).
- Quy tắc ứng xử: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Lỗ hổng bảo mật: [SECURITY.md](SECURITY.md), đừng mở issue công khai.

## Tài liệu

- [FEATURES-vi.md](docs/FEATURES-vi.md): toàn bộ tính năng, 5 chế độ hiển thị, hướng dẫn từng phần.
- [README-en.md](docs/README-en.md): English readme.
- [SECURITY.md](SECURITY.md): ranh giới tin cậy, rủi ro còn lại, cách tự kiểm tra và thu hồi quyền
  ([bản tiếng Anh](docs/SECURITY-en.md)).
- [ARCHITECTURE-vi.md](docs/ARCHITECTURE-vi.md): kiến trúc bộ gõ, dành cho người đọc code.
- [Bản phát hành](https://github.com/fundokukiri/ibus-mangrs/releases): thay đổi từng bản, gói cài
  và SHA256SUMS.
- Luật cho Chrome/Firefox trên GNOME Wayland cần extension kèm theo, xem data/extension/README.md.

## Ghi công

- [**IBus Bamboo**](https://github.com/BambooEngine/ibus-bamboo): Bản quyền (C) 2018 Luong Thanh
  Lam, [GPL-3.0](https://github.com/bambooengine/ibus-bamboo?tab=GPL-3.0-1-ov-file).
- [**bamboo-core (Rust)**](https://github.com/bamboo-vi/bamboo-core): Bản quyền (C) 2026 Dao Trong Nguyen,
  [MIT](https://github.com/bamboo-vi/bamboo-core?tab=MIT-1-ov-file).
- [**bamboo-core (Go)**](https://github.com/BambooEngine/bamboo-core): Bản quyền (C) 2018 Luong
  Thanh Lam, [MIT](https://github.com/BambooEngine/bamboo-core?tab=MIT-1-ov-file).
- [**fcitx5-lotus**](https://github.com/LotusInputMethod/fcitx5-lotus): Bản quyền (C) 2025 Vo Ngo Hoang Thanh, 2026 Nguyen Hoang Ky,
  [GPL-3.0](https://github.com/LotusInputMethod/fcitx5-lotus?tab=GPL-3.0-1-ov-file).

## Giấy phép

[LICENSE](LICENSE), GNU General Public License v3.0.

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
