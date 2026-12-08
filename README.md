<p align="center">
  <img src="data/icons/logo.png" alt="Logo MăngRS" width="360">
</p>

# MăngRS

**Tiếng Việt** | [English](docs/README-en.md)

Bộ gõ tiếng Việt cho **IBus**, viết bằng **Rust** trên nền
[`bamboo-core`](https://crates.io/crates/bamboo-core). 9 kiểu gõ, 11 bảng mã, 5 chế độ gõ,
cửa sổ cài đặt GTK4, gõ tắt, bảng chọn emoji tại con trỏ và luật riêng cho từng ứng dụng.

> Phát triển và thử nghiệm trên **Arch Linux** (IBus 1.5.35, GNOME 51, Wayland). **Chưa thử trên
> X11** (Xorg) — nếu bạn chạy phiên X11, hãy gửi báo cáo kèm log. Chỉ cần IBus ≥ 1.5 và GTK4 +
> libadwaita — nơi nào IBus chạy được thì bộ gõ này chạy được. Rất mong phản hồi từ người dùng các
> distro khác.

Toàn bộ tính năng và hướng dẫn sử dụng nằm ở **[FEATURES-vi.md](docs/FEATURES-vi.md)** — file này chỉ
tập trung vào cài đặt và xử lý sự cố.

## Yêu cầu

| Bản phân phối   | Gói cần có (trình cài một dòng tự lo)                                       |
| --------------- | ---------------------------------------------------------------------------- |
| Arch            | `ibus` `gtk4` `libadwaita` `dbus` + `gcc` `make` `pkgconf`                   |
| Debian / Ubuntu | `ibus` `libgtk-4-dev` `libadwaita-1-dev` `libdbus-1-dev` + build-essential   |
| Fedora          | `ibus` `gtk4-devel` `libadwaita-devel` `dbus-devel` + `gcc` `make`           |

Trình cài nhận diện distro (apt / pacman / dnf / zypper), thiếu gói gì cài nấy, Rust cài qua
rustup. Cần GTK 4.10+ và libadwaita 1.5+ (Ubuntu 22.04 chỉ có GTK 4.6). Chỉ Arch được thử kỹ.
IBus phải là bộ quản lý input của hệ thống (GNOME mặc định đã vậy).

## Cài đặt

### Một dòng lệnh (online)

Tải mã nguồn, biên dịch và cài luôn; thiếu gì trình cài tự cài thêm nên máy chỉ cần có `curl`
(hoặc `wget`) và `sudo`. Quyền `/dev/uinput` được thiết lập qua ACL của phiên đăng nhập (không
cần nhóm); module `uinput` cũng được nạp ngay và tự nạp mỗi lần khởi động; gói chỉ dùng để
biên dịch sẽ được gỡ sau khi xong, chạy lại không cài đúp. Thêm
`--demo` để chạy thử toàn bộ các bước mà không đụng gì vào máy:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
# hoặc khi máy không có curl:
wget -qO- https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

(Đẩy script từ mạng vào `sh` là chạy code người khác — không yên tâm thì đọc script trước.)

Muốn gỡ sạch:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/uninstall.sh | sh
```

Thêm `PURGE_CONFIG=1` phía trước lệnh để xoá luôn `~/.config/ibus-mangrs`; chạy thường giữ
nguyên cấu hình của bạn. `--demo` cho xem quá trình gỡ mà không xoá gì.

### Gói cài sẵn (Ubuntu/Debian, Fedora)

Mỗi bản phát hành có `.deb` cho Ubuntu 24.04 trở lên và Debian 13 trở lên, `.rpm` cho Fedora 41
trở lên, biên dịch sẵn cho x86_64. Gói khai báo phiên bản tối thiểu của glibc, GTK và
libadwaita nên trên bản cũ hơn nó sẽ từ chối cài thay vì cài rồi không chạy:

```sh
sudo apt install ./ibus-mangrs_1.3.4_amd64.deb      # Ubuntu / Debian
sudo dnf install ./ibus-mangrs-1.3.4-1.x86_64.rpm    # Fedora
ibus restart
```

**Debian 12** chỉ có bản **chỉ engine** (`ibus-mangrs_1.3.4.bookworm_amd64.deb`): Debian 12 giữ
glibc 2.36 và libadwaita 1.2, không đủ cho cửa sổ cài đặt GTK4, nên bản này không có giao diện —
chỉnh bằng `~/.config/ibus-mangrs/config.toml`. Bản đầy đủ từ chối cài trên Debian 12 thay vì
cài rồi không chạy.

Gói đã lo phần đăng ký IBus, icon, mục ứng dụng và quyền `/dev/uinput` (udev rule + nạp module).
Gói **không** kèm model dự phòng đoán 96 MB: engine vẫn gõ bình thường, chỉ mất phần gợi ý từ.
Muốn có gợi ý, chạy `sudo ./scripts/install.sh` một lần từ tarball phát hành, nó tải model về.

### Từ mã nguồn

```sh
# Arch / Manjaro / EndeavourOS
sudo pacman -S --needed gcc pkgconf ibus dbus gtk4 libadwaita desktop-file-utils

# Debian / Ubuntu / Mint / Pop!_OS
sudo apt install gcc libc6-dev pkg-config ibus libdbus-1-dev libgtk-4-dev \
    libadwaita-1-dev desktop-file-utils

# Fedora / RHEL / CentOS
sudo dnf install gcc pkgconf-pkg-config ibus dbus-devel gtk4-devel \
    libadwaita-devel desktop-file-utils

# openSUSE
sudo zypper install gcc pkg-config ibus dbus-1-devel gtk4-devel \
    libadwaita-devel desktop-file-utils

# Rust (mọi distro)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

cargo build --release --features gui
sudo ./scripts/install.sh
ibus restart
```

Script copy engine vào `/usr/lib/ibus-mangrs/`, đăng ký component cho IBus, cài udev rule và
**gỡ bạn khỏi nhóm `input`** nếu bản cũ đã thêm (hiệu lực từ lần đăng nhập sau). Gỡ:
`sudo ./scripts/uninstall.sh` (giữ nguyên cấu hình) — script gỡ luôn extension theo dõi focus
`mangrs-focus@fundokukiri` nếu bạn đã cài nó từ cửa sổ cài đặt. Trên Arch thì gọn hơn:
`makepkg -si`.

### Model dự đoán (gợi ý từ)

Bộ gõ chạy được ngay mà không cần model — thiếu model thì bảng gợi ý chỉ còn emoji theo từ
khóa. Gợi ý từ tiếng Việt/Anh cần file model khoảng **100 MB**, và bộ gõ chỉ đọc đúng một chỗ:

```
~/.config/ibus-mangrs/model/mangrs-ngram-v1.1.bin
```

Không cần root, không đặt gì vào `/usr/share`. Cách lấy model:

- Mở cửa sổ cài đặt, bật **Gợi ý từ khi gõ** — chưa có model thì cửa sổ hỏi và tải giúp.
- Hoặc bấm **Tải về** ở hàng "Model gợi ý từ" trong trang **Gỡ lỗi**.
- Hoặc để `scripts/install.sh` tải và đặt giúp (xem dưới).

Thư mục `model/` giữ được nhiều phiên bản: engine dùng bản có số phiên bản cao nhất (`v1.10`
thắng `v1.9`) và không xoá bản cũ — muốn dọn thì tự xoá. `MANGRS_MODEL_PATH=/đường/dẫn/model.bin`
ép engine dùng một file khác (tiện cho việc thử nghiệm).

Model **không nằm trong repo mã nguồn**: nó ở repo riêng
[ibus-mangrs-model](https://github.com/fundokukiri/ibus-mangrs-model), chia 96 phần 1 MB trong
thư mục `model/` cho vừa giới hạn file của GitHub. Repo mã nguồn chỉ giữ một submodule trỏ sang
đó, nên zip mã nguồn nhẹ.

- Clone mã nguồn: `git clone --recurse-submodules` (hoặc chạy `git submodule update --init`
  sau khi clone).
- Tải zip/tarball từ GitHub thì **không** có model: `sudo ./scripts/install.sh` tự tải model về,
  nối phần và đặt vào `~/.config/ibus-mangrs/model/` **của người chạy sudo**; không có mạng thì bỏ
  qua và bộ gõ vẫn cài xong (chỉ mất gợi ý từ).
- `sudo ./scripts/uninstall.sh` **giữ** model và `~/.config/ibus-mangrs`: chúng là của bạn, không
  phải của gói. Bản cũ từng cài dưới `/usr/share/ibus-mangrs/model/` thì được dọn.

Nối tay từ repo model:

```sh
git clone https://github.com/fundokukiri/ibus-mangrs-model
ibus-mangrs-model/merge_chunks.sh /tmp/model
install -Dm644 /tmp/model/mangrs-ngram-v1.1.bin ~/.config/ibus-mangrs/model/
```

Gói `makepkg -si` trên Arch chỉ cài bộ gõ, model lấy từ cửa sổ cài đặt như trên. File model chỉ
được đọc lại khi cấu hình nạp lại, nên sau khi đặt file hãy chạy `ibus restart` (hoặc đổi một mục
bất kỳ trong cửa sổ cài đặt).

Gói `makepkg -si` trên Arch tải model từ repo đó (`source=("…::git+https://…")`). File model chỉ
được đọc lại khi cấu hình nạp lại, nên sau khi đặt file hãy chạy `ibus restart` (hoặc đổi một mục
bất kỳ trong cửa sổ cài đặt).

### Cấp quyền `/dev/uinput` (làm tay)

Bộ gõ nhấn **phím thật** qua `/dev/uinput` cho những app không xoá chữ được qua IBus; thiếu
quyền ghi thì app đó không gõ được dấu. Quyền đến từ ACL của **phiên đăng nhập** (logind),
không phải từ nhóm. Tạo `/etc/udev/rules.d/70-uinput.rules` (mẫu có sẵn trong
`data/rules/70-uinput.rules`):

```
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", TAG+="uaccess"
```

Sau đó nạp module, nạp lại rule và đăng nhập lại một lần (ACL chỉ được cấp khi phiên đang
hoạt động):

```sh
sudo modprobe uinput    # nạp module ngay — nhiều distro không tự nạp, thiếu nó thì chưa có /dev/uinput
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
echo uinput | sudo tee /etc/modules-load.d/uinput.conf   # tự nạp mỗi lần khởi động
getfacl -p /dev/uinput            # phải có user:<bạn>:rw-
```

**Nếu bản cũ bảo bạn vào nhóm `input`, hãy ra khỏi nhóm đó** (`sudo gpasswd -d $USER input`,
đăng nhập lại sau đó) — nhóm này đọc được mọi bàn phím của máy. **Nếu còn
`/etc/udev/rules.d/80-uinput.rules` từ bản cũ**, xoá nó đi: udev đọc cả hai file nên bản cũ
vẫn còn hiệu lực. Chi tiết đầy đủ: [SECURITY.md](SECURITY.md).

## Bật bộ gõ

1. `ibus restart` (sau khi cài hoặc nâng cấp binary).
2. **Settings → Keyboard → Input Sources → +** → *Vietnamese* → **MăngRS**
   (hoặc `ibus engine ibus-mangrs`).
3. `Super+Space` đổi giữa các nguồn nhập (phím riêng của GNOME); bánh răng cạnh tên bộ gõ
   mở cửa sổ cài đặt.

## Các tệp cấu hình

```
~/.config/ibus-mangrs/config.toml     # toàn bộ cài đặt, sửa là áp dụng sau khoảng 1 giây
~/.config/ibus-mangrs/macros.toml     # gõ tắt, mỗi dòng key=nội dung, có $TIME / $DATE
~/.config/ibus-mangrs/emoji.toml      # emoji riêng, dạng tên = "ký tự"
~/.cache/ibus-mangrs/debug.log        # nhật ký gỡ lỗi (khi bật Chế độ gỡ lỗi), tự xoay ở 5 MB
```

## Gửi báo lỗi

Có lỗi khi gõ thì gửi kèm log — người sửa không đoán được từ mô tả bằng lời. Cách nhanh nhất:

1. Mở cửa sổ cài đặt, vào trang **_Gỡ lỗi_**. Chưa thấy trang này thì bật một trong ba công tắc
   ở trang _Cài đặt nâng cao_ trước (mục đích là bật ghi nhật ký).
2. Gõ lại đúng chỗ bị lỗi vài lần, rồi **giữ nguyên app đó** mở cửa sổ cài đặt.
3. Bấm **_Sao chép báo cáo_** (tab _Nhật ký trực tiếp_) — nội dung đã là Markdown để dán thẳng vào
   issue GitHub: mở đầu là kết quả _Kiểm tra nhanh_ ở tab _Thông tin hệ thống_ (`[OK]` /
   `[CẦN CHÚ Ý]` cho engine, extension, phiên, cách chèn, bản mới), tiếp theo là các hàng môi trường,
   những mục `config.toml` khác mặc định và 100 dòng nhật ký cuối.
4. Dán vào biểu mẫu báo lỗi <https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml>.

Nếu cần gửi nhiều hơn 100 dòng, đính kèm cả tệp `~/.cache/ibus-mangrs/debug.log` (và
`debug.log.old` nếu có), thêm `journalctl --user -b | grep -i mangrs`.

Chưa chắc là lỗi, hoặc muốn bàn một đề xuất trước khi mở issue:
<https://github.com/fundokukiri/ibus-mangrs/discussions>.

Những điều nên biết trước khi gửi:

- Theo mặc định nhật ký **không ghi nội dung bạn gõ** — chỉ ghi quyết định: con trỏ, độ dài, kiểu
  xoá. Công tắc _Ẩn nội dung gõ và macro khi sao chép_ (mặc định bật) thay chữ đã gõ bằng `***`
  khi chép báo cáo.
- Nếu bạn tự bật thêm mức ghi nội dung gõ (để tái hiện lỗi mất chữ), nhớ **đừng dán nội dung
  nhạy cảm** — log ở mức đó ghi nguyên văn những gì đã gõ trong ô đang focus.
- Ghi nhật ký là ghi mỗi phím, nên tắt lại khi không cần: trang _Cài đặt nâng cao_, mục
  _Chế độ gỡ lỗi_.
- Muốn tự đọc log: mỗi dòng mở đầu bằng `<mili-giây> <tag> <trường>=<giá trị>`; dòng lỗi mang
  `ok=0`, nên `grep ' ok=0'` là ra mọi lỗi, `grep ' del '` là ra đường xoá chữ, `grep 'ctx focus'`
  là ra chuyện đổi cửa sổ. Dòng lặp liên tiếp được giữ một lần kèm `rep=<số lần>`.

## Lỗi thường gặp

- **Không thấy bộ gõ trong danh sách Input Sources**: chạy `ibus write-cache --system` rồi
  `ibus-daemon -drx`; kiểm tra `/usr/share/ibus/component/mangrs.xml` có tồn tại.
- **Gõ không ra dấu trong vài app** (Sublime, app XWayland): `/dev/uinput` thiếu hoặc không
  ghi được — xem phần cấp quyền ở trên. Kiểm tra ACL bằng `getfacl -p /dev/uinput`.
- **Vừa cài/nâng cấp xong vẫn hành xử như bản cũ**: engine đang chạy vẫn là code cũ —
  `ibus restart` sau mỗi lần thay binary.
- **Đổi chế độ mà chẳng ăn gì**: app đó đang có luật riêng đè lên chế độ chung (xem
  docs/FEATURES-vi.md phần *Luật theo app*).
- **App XIM (JetBrains) hay app X11 khó tính**: thử hai công tắc *Tương thích X11/XIM* trong
  trang *Tinh chỉnh* của GUI.

## Tài liệu khác

- [FEATURES-vi.md](docs/FEATURES-vi.md) — tính năng đầy đủ, 5 chế độ gõ, hướng dẫn sử dụng từng phần.
- [README-en.md](docs/README-en.md) — English readme.
- [SECURITY.md](SECURITY.md) — ranh giới tin cậy, rủi ro còn lại, cách kiểm tra và thu hồi quyền
  (bản tiếng Anh: [docs/SECURITY-en.md](docs/SECURITY-en.md)).
- [ARCHITECTURE.md](docs/internal/ARCHITECTURE.md) — kiến trúc engine (dành cho người sửa code).
- [CHANGELOG.md](docs/internal/CHANGELOG.md) — thay đổi theo từng bản phát hành.
- Phím tắt mở bằng GUI; luật cho Chrome/Firefox trên GNOME Wayland cần GNOME Shell extension
  kèm theo (`data/extension/README.md`).

## Ghi công

- [**IBus Bamboo:**](https://github.com/BambooEngine/ibus-bamboo) Bản quyền (C) 2018 Luong Thanh Lam, giấy phép [GPL-3.0](https://github.com/bambooengine/ibus-bamboo?tab=GPL-3.0-1-ov-file).
- [**bamboo-core (Rust):**](https://github.com/bamboo-vi/bamboo-core) thư viện thuật toán gõ tiếng Việt viết bằng Rust, giấy phép [MIT](https://github.com/bamboo-vi/bamboo-core?tab=MIT-1-ov-file).
- [**bamboo-core (Go):**](https://github.com/BambooEngine/bamboo-core) Bản quyền (C) 2018 Luong Thanh Lam, giấy phép [MIT](https://github.com/BambooEngine/bamboo-core?tab=MIT-1-ov-file).
- [**fcitx5-lotus:**](https://github.com/LotusInputMethod/fcitx5-lotus) Bản quyền (C) 2025 Võ Ngô Hoàng Thành, 2026 Nguyễn Hoàng Kỳ, giấy phép [GPL-3.0](https://github.com/LotusInputMethod/fcitx5-lotus?tab=GPL-3.0-1-ov-file).

## License

MăngRS phát hành theo **GNU General Public License v3.0** — toàn văn trong [LICENSE](LICENSE).
Phần văn bản pháp lý giữ nguyên tiếng Anh:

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
