# Tính năng và hướng dẫn sử dụng — MăngRS

Cài đặt, xử lý sự cố và gửi báo lỗi: [README.md](../README.md). Bản tiếng Anh:
[FEATURES-en.md](FEATURES-en.md). Mỗi mục dưới đây chỉ nói về hành vi người dùng thấy, kèm ví dụ gõ.

## Mục lục

- [Gõ](#gõ): [chế độ gõ](#các-chế-độ-gõ) · [kiểu gõ và bảng mã](#kiểu-gõ-và-bảng-mã) · [tuỳ chọn gõ](#tùy-chọn-gõ) · [Backspace và xoá dấu](#backspace-và-xoá-dấu) · [sửa dấu từ đã gõ](#sửa-dấu-từ-đã-gõ-thử-nghiệm) · [chữ hiện từng phím](#chữ-hiện-từng-phím-ở-flow)
- [Tuỳ biến](#tuỳ-biến): [gõ tắt và từ điển](#gõ-tắt-và-từ-điển) · [emoji](#emoji) · [luật theo app](#luật-theo-app) · [phím tắt](#phím-tắt) · [menu panel và cửa sổ cài đặt](#menu-trên-panel-và-cửa-sổ-cài-đặt)
- [Nâng cao](#nâng-cao): [gỡ lỗi](#gỡ-lỗi) · [model gợi ý từ và cập nhật](#model-gợi-ý-từ-và-cập-nhật)

## Gõ

### Các chế độ gõ

Năm chế độ, mỗi chế độ một hợp đồng riêng (giá trị config trong ngoặc; mặc định nhà máy đầu
tiên):

| Chế độ (giá trị config)     | Cách hoạt động                                                                                              |
| --------------------------- | ----------------------------------------------------------------------------------------------------------- |
| **Gạch chân** (`preedit`, mặc định) | chữ hiện ngay tại con trỏ có gạch chân, hết từ thì vào văn bản; click hay đổi cửa sổ không mất chữ  |
| **Surrounding text** (`surrounding`) | phím nào vào ngay phím đó; đuôi có dấu được xoá viết lại qua `DeleteSurroundingText`, có đối chiếu với chữ app báo về để tự sửa |
| **Flow** (`flow`)           | phím thô được gửi thẳng khi gõ; mỗi phím đổi composition được áp dụng ngay thành mini-burst (chữ có dấu hiện từng phím); hết từ thì từ hoàn chỉnh vào văn bản |
| **Forward Backspace** (`forwardbackspace`) | phím nào vào ngay phím đó; phần xoá đuôi đi bằng sự kiện phím Backspace gửi qua IBus; không bao giờ rơi về preedit |
| **OFF** (`off`)             | tắt xử lý tiếng Việt; gõ tắt và tự viết hoa vẫn chạy                                                        |

Đổi chế độ ở menu bộ gõ, hàng _Chế độ gõ_ trong cửa sổ cài đặt, phím tắt xoay vòng, hoặc theo
từng app qua **Luật theo app**.

Cả năm chế độ luôn có mặt ở mọi nơi: menu bộ gõ, hàng chọn chế độ, luật theo app và phím tắt
xoay vòng. File cấu hình cũ còn khoá `visible_modes` vẫn nạp bình thường và khoá đó bị bỏ qua.

- **Flow** cần một đường chèn phím bơm phím hoạt động (kernel `/dev/uinput` mặc định, hoặc giao thức
  virtual-keyboard của compositor trên Hyprland/wlroots); không có thì **Forward Backspace**
  gánh thay và bộ gõ tự xin lại đường chèn phím sau một khoảng chờ.
- **Forward Backspace** không cần gì ngoài IBus: phần xoá đi bằng sự kiện phím gửi tiếp, nên
  chạy được trên GNOME Wayland (nơi cấm bơm phím) và app XIM.
- Config hay luật còn giữ giá trị cũ tự chuyển khi nạp: `nonpreedit` → `surrounding`,
  `turbo`/`select`/`smoothforward` → `flow`, `forwardselect` và chính tả cũ `forwardkeyevent`
  → `forwardbackspace`, `defaulttyping` → `off`, `auto` → `preedit`. File cũ vẫn nạp, không có
  gì bị ghi đè ngầm.

### Kiểu gõ và bảng mã

**9 kiểu gõ sẵn** — Telex (`tieengs` → `tiếng`), Telex 2, Telex W (`asz` → `a`), Telex + VNI,
Telex + VNI + VIQR, VNI (`tie6ng1`), VNI bàn phím Pháp, VIQR và bố cục Microsoft
(`ti3ng8` → `tiếng`).

**11 bảng mã xuất ra** — Unicode (mặc định), VNI, VIQR, TCVN3, VISCII, VPS, CP1258, BKHCM,
Vietware X, Vietware Full, NFD. Chỉ văn bản gửi vào app được encode; bảng mã legacy đổi cả số
lượng ký tự nên cả từ được viết lại với số lần xoá đúng.

### Tùy chọn gõ

- Dấu kiểu mới `hòa` hay kiểu cũ `hoà` (*Kiểu gõ dấu hiện đại*).
- Gõ dấu tự do (`hoangf` → `hoàng`) — dấu đặt sai vị trí vẫn nhận.
- Tự sửa âm tiết sai (invalid syllable quay về phím gốc, trừ từ còn mở như `đuo`).
- Tự buông từ tiếng nước ngoài (`windowf` giữ nguyên) — từ điển cá nhân không bao giờ bị tự sửa.
- Giữ nguyên phím gõ sau URL/email/đường dẫn (`example.tieeng` không thành `example.tiêng`);
  chỉ URL thật (`https://…`, `www.`, `word://`) mới bật chế độ giữ nguyên, gồm cả query và
  fragment. Thêm ký tự giữ nguyên riêng trong trang *Thử nghiệm*.
- `w` → `ư`, `[` `]` → `ơ` `ư`, `--` → `—`, tự viết hoa sau `. ! ?` và Enter, hai dấu cách
  thành dấu chấm.

### Backspace và xoá dấu

Dropdown *Xóa dấu bằng Backspace* (trang *Dấu & tự động*) quyết định Backspace xử lý từ đang
có dấu thế nào. Từ v1.3.3 đây là **một** hàng với sáu lựa chọn: câu hỏi "phím dấu gõ cuối thì
sao" nhập vào cùng danh sách thay vì nằm ở dropdown thứ hai.

| Lựa chọn | Hành vi | Ví dụ |
| --- | --- | --- |
| **Gỡ dấu trước** | bỏ dấu trước, rồi mới tới chữ | `haj` + Backspace → `ha`; `tieengs` → `tiêng` |
| **Lùi từng phím** | hoàn tác phím gõ cuối | `hasf` + Backspace → `há` |
| **Xóa từng ký tự** (mặc định) | xoá ký tự cuối trên màn hình, dấu đi cùng chữ | `haj` → `h`; `chaoff` → `chao` |
| **Xóa & nhả phím** | như trên, nhưng phím dấu gõ cuối được nhả lại trước | `haj` → `ha`; `tieengs` → `tiêng` |
| **Xóa & hoàn dấu** | xoá chữ rồi bật lại dấu vừa gỡ | `chaoff` → `chào`; `haj` → `h` |
| **Xóa đầy đủ** | gộp hai kiểu trên: nhả phím dấu và hoàn dấu | như cả hai dòng trên |

Ở **Flow**, xóa vào phần kết thúc của từ đã hoàn thành là xoá thuần — **một Backspace xoá
đúng một ký tự**, không bơm phím nào. Xoá dấu cách sau `chào ` thì `chào` quay lại nguyên
trạng, **kể cả dấu**, để sửa tiếp; Backspace tiếp theo mới bỏ dấu theo dropdown. Xoá một từ
gõ sai phía trước từ đã xong không còn làm mất chữ của từ đó (`chịu t` + 2 Backspace giữ
nguyên `chịu`).

### Sửa dấu từ đã gõ (thử nghiệm)

Bật ở trang *Thử nghiệm*. Đặt con trỏ trong hoặc ngay sau một từ đã chốt — bằng phím mũi tên,
bấm chuột, hoặc **Backspace lùi về sau từ đó** (`Xin chao các bạn nhé` + Backspace về `Xin chao|`)
— rồi gõ phím dấu: cả từ được sửa dấu (`chao` + `f` → `chào`). Một hàng, năm lựa chọn: *Tắt*, *Cuối từ, giữ chỗ* (mặc định), *Trong từ, giữ chỗ*,
*Cuối từ, về cuối*, *Trong từ, về cuối* — "giữ chỗ" là con trỏ đứng yên nơi bạn vừa gõ, "về cuối"
là con trỏ tới cuối từ sau khi sửa. Luật
giống hệt lúc đang gõ trong từ: gõ lại đúng dấu đang có thì **dấu bị bỏ và chữ vẫn được gõ**
(`chào` + `f` → `chaof`), gõ dấu khác thì dấu đổi (`chào` + `s` → `cháo`); còn muốn gỡ dấu mà không
thêm chữ thì dùng phím xoá dấu — `z` với Telex, `0` với VNI/VIQR (`chào` + `z` → `chao`). Chỉ đổi
dấu, không đổi chữ, và chỉ chạy khi app báo được chữ quanh con trỏ.

### Chữ hiện từng phím ở Flow

Luôn bật (không còn công tắc): gõ `ee` thấy ngay `ê` thay vì đợi hết từ; độ trễ chỉnh được ở
hàng _Hiện dấu từng bước_ (mặc định 20 ms). Click chuột hay đổi cửa sổ không mất chữ đang gõ
dở — preedit vào văn bản đúng như đang hiện, kể cả chỗ sửa tắt như `ddc` → `đc`.

## Tuỳ biến

### Gõ tắt và từ điển

- **Gõ tắt** (`macros.toml`): mỗi dòng `key=chữ thay vào`, hỗ trợ `$TIME` / `$DATE` và viết hoa
  thông minh. Từ khoá trùng từ tiếng Việt thật chỉ nở khi bật *Gõ tắt nở cả trên từ hợp lệ*
  (trang *Thử nghiệm*).

### Emoji

- Gõ `:tên:` ra emoji (bật trong trang *Emoji*, mặc định tắt) — 1.940 emoji tìm được bằng cả
  tiếng Việt lẫn tiếng Anh; chỉ dấu `:` kết thúc mới quyết định, nên chữ gõ sau `:` không mất dấu.
- Bảng chọn emoji tại con trỏ qua phím tắt: các lựa chọn gần đây đứng trước, gõ chữ để tìm,
  số để chọn, Enter đưa ký tự vào văn bản.
- Bộ riêng của bạn dạng `tên = "ký tự"` trong `~/.config/ibus-mangrs/emoji.toml`.

### Luật theo app

Một luật ép một chế độ gõ cho một ứng dụng và đè lên chế độ chung; luật nào khớp trước ăn
trước nên xếp luật cụ thể lên trên luật chung. Tên app khớp theo chuỗi con không phân biệt
hoa/thường (`term` ăn cả `xterm`); pattern đặc biệt `none` nhắm những app không bao giờ báo tên.
Làm trong GUI trang *Luật theo app* (chọn app, chọn chế độ), qua phím tắt bảng chọn luật, hoặc
sửa tay trong `~/.config/ibus-mangrs/config.toml` (sửa là áp dụng sau khoảng 1 giây):

```toml
[[app_rules]]
pattern = "chrome"
mode = "preedit"

[[app_rules]]
pattern = "sublime_text"
mode = "surrounding"
```

Giá trị `mode`: `preedit` (mặc định), `surrounding`, `flow`, `forwardbackspace`, `off` — giá
trị cũ vẫn nạp và tự chuyển về giá trị mới. Luật trỏ tới chế độ đang bị ẩn được giữ trong file
nhưng bị bỏ qua cho tới khi chế độ đó hiện lại.

Bộ gõ không mang luật nào sẵn. Engine có sẵn cơ chế bảo vệ cho các client hay nuốt thao tác
xoá (Chrome, Chromium, Edge, Brave, Vivaldi và các app Electron như VS Code, Slack, Discord):
nếu một chế độ có xoá-ghi-lại đang bật ở đó, bộ gõ dùng preedit thay vì để chữ bị lặp.
Muốn app đó dùng chế độ khác, tự thêm luật.

Chrome và Firefox trên GNOME Wayland chỉ hiện với IBus như một relay vô danh: muốn đặt luật
cho chúng phải cài kèm GNOME Shell extension (`../data/extension/README.md`) rồi
đăng xuất đăng nhập lại.

### Phím tắt

Cả bốn khe phím tắt có sẵn (bật/tắt tiếng Việt, xoay vòng chế độ gõ, bảng chọn luật theo app,
bảng emoji) mặc định chưa gán phím — đặt trên trang *Phím tắt*. Ngoài ra **13 chức năng** gán
phím được: đổi kiểu gõ, xoay bảng mã, mở cài đặt ở trang cụ thể, và các công tắc chữ
(`--`, hai dấu cách, tự viết hoa...). `Super+Space` là phím đổi nguồn nhập của GNOME, không
phải phím tắt của MăngRS.

### Menu trên panel và cửa sổ cài đặt

- **Menu trên panel sửa được** (trang *Menu panel*): thư mục (một cấp), chức năng, ba nhóm
  chọn (Bảng mã / Kiểu gõ / Chế độ gõ), đường phân cách, sắp xếp, đổi tên, đặt lại về menu
  mặc định; thiết kế lưu trong `config.toml` và tới panel trong khoảng một giây.
- **Cửa sổ cài đặt GTK4 + libadwaita** (13 trang, tiếng Việt hoặc tiếng Anh — hàng ở _Cài đặt
  khác_ đổi ngôn ngữ): sửa gì cũng áp dụng sau khoảng 1 giây, không cần restart IBus, và toàn
  bộ thiết lập sao lưu ra một tệp JSON duy nhất.

## Nâng cao

### Gỡ lỗi

- **Trang _Gỡ lỗi_** (hiện ra khi bật một trong ba công tắc ở _Cài đặt nâng cao_) là **một cột** giữa
  cửa sổ, chia hai tab: _Nhật ký trực tiếp_ và _Thông tin hệ thống_. Thẻ trên cùng cho biết bộ gõ có
  đang chạy (PID, thời gian chạy, phiên bản), độ trễ trung bình và lớn nhất của 200 phím gần nhất
  kèm biểu đồ cột nhỏ, và nút làm mới để khởi động lại IBus.
- **Nhật ký**: ô lọc theo chữ bất kỳ, danh sách chọn loại dòng (_Tất cả các loại_, _Phím gõ_, _Chèn
  chữ_, _Xoá chữ_, _Sự kiện bộ đệm_, _Dòng báo lỗi_), nút _Tạm dừng ghi log_ (bộ gõ ngừng ghi, nút
  đổi sang màu nhấn khi đang tạm dừng, trạng thái được nhớ trong `config.toml`) và _Xoá log_ (hỏi
  trước). Khung log cao cố định và luôn bám dòng mới nhất; mỗi dòng cho biết nó đến sau dòng trên bao
  nhiêu mili-giây, thuộc loại nào, và phím đã giải mã (`BackSpace (0xff08) thả`). Mỗi dòng mở đầu
  bằng một tag ngắn (`st`, `ins`, `del`, `buf`, `key`, `ctx`, `cfg`, `ext`) rồi các trường `k=v`;
  dòng lỗi mang `ok=0`, dòng lặp liền nhau được gộp kèm `rep=N` — nhờ vậy một câu hỏi chỉ cần một lần
  `grep`.
- **_Thử gõ_** là ô nhập đi qua IBus như mọi ứng dụng, nên nhật ký và hai số độ trễ chạy theo ngay;
  dòng `Bộ đệm` dưới ô cho biết trong ô đang có gì và bộ gõ có đang soạn từ hay không. Cạnh nút _Sao chép
  báo cáo_ là nút hình con mắt: mắt gạch chéo (mặc định) thì báo cáo thay chữ đã gõ bằng `***` và
  macro chỉ còn số lượng, mắt mở thì báo cáo giữ nguyên chữ đã gõ.
- **Tab _Thông tin hệ thống_** mở đầu bằng nhóm _Kiểm tra nhanh_: năm hàng, mỗi hàng một chấm màu,
  nói ngay bộ gõ có chạy, extension có trả lời, phiên là wayland hay X11, cách chèn đã chọn có dựng
  được không, và có bản mới hơn bản đang chạy không. Báo cáo sao chép mở đầu bằng chính các kết quả
  đó dưới dạng `[OK]` / `[CẦN CHÚ Ý]`.
- **Ba nhóm thông tin** đọc như phần còn lại của cửa sổ: _Hệ thống_ (phiên bản IBus, extension, hệ
  điều hành, kernel, DE/WM, phiên), _Cách chèn_ (chế độ gõ toàn cục, một hàng _Backend_ ghép
  `lựa chọn → đang dùng`) và _Tệp_ (_Model gợi ý từ_, `config.toml`, `debug.log`); cả ba không có
  tiêu đề nhóm để hai cột thẳng mép trên. Cửa sổ rộng thì _Hệ thống_ đứng một cột, _Cách chèn_ và
  _Tệp_ xếp cột còn lại; cửa sổ hẹp hơn 720sp thì gập về một cột theo đúng thứ tự đó. Giá trị hiện
  monospace căn phải, cắt giữa bằng `…` khi dài; hàng _Tệp_ có nút mở thư mục chứa.
- **_Sao chép báo cáo_** tạo Markdown để dán thẳng vào biểu mẫu báo lỗi trên GitHub: kết quả _Kiểm
  tra nhanh_, các hàng môi trường (chỉ hàng đáng xem), những mục `config.toml` khác mặc định và 100
  dòng nhật ký cuối. Nút hình con mắt cạnh đó thay chữ bạn gõ bằng `***` khi đang gạch chéo.
- Tệp nhật ký nằm ở `~/.cache/ibus-mangrs/debug.log`, và tự xoá trắng để ghi lại từ đầu khi quá 25 MB (không giữ tệp cũ).

### Model gợi ý từ và cập nhật

- **Model gợi ý từ** (~100 MB) tải ngay trong cửa sổ: bật _Gợi ý từ khi gõ_ khi chưa có model thì
  cửa sổ hỏi rồi tải, có thanh tiến trình và nút _Huỷ_ (huỷ hoặc chọn _Để sau_ thì công tắc tắt lại).
  Hàng _Model gợi ý từ_ ở trang _Gỡ lỗi_ có nút _Tải về_ riêng, chỉ hiện khi chưa có model. Model nằm
  ở `~/.config/ibus-mangrs/model/`, không cần root; thư mục giữ được nhiều phiên bản và bộ gõ dùng
  bản có số phiên bản cao nhất.
- **Ngôn ngữ gợi ý** nằm ngay dưới công tắc _Gợi ý từ khi gõ_ (và ẩn đi khi công tắc tắt): _Cả tiếng
  Anh và tiếng Việt_ (mặc định), _Chỉ tiếng Việt_, _Chỉ tiếng Anh_. Chọn một tiếng thì dải gợi ý chỉ
  lấy từ tiếng đó — hữu ích cho ô soạn tiếng Anh. Hộp thoại riêng của từng ứng dụng cũng có hàng này,
  nên một app có thể chỉ gợi ý tiếng Anh trong khi phần còn lại vẫn cả hai.
- **Kiểm tra cập nhật**: hàng _Giới thiệu_ ở thanh bên hiện một biểu tượng tròn màu cyan khi có bản
  mới; bấm vào mở hộp thoại _Đã có bản x.y.z_ với hai nút _Huỷ_ và _Cập nhật ngay_. Tab _Chung_ có
  hàng _Kiểm tra phiên bản mới_ với nút _Kiểm tra ngay_ — kiểm tra ngay, không chờ lần tự động trong
  ngày; không có bản mới thì báo bằng toast. _Cập nhật ngay_ tải đúng gói của máy, đối chiếu SHA-256
  với `SHA256SUMS` của bản phát hành rồi mới cài (Arch: chạy `install.sh` qua `pkexec`); máy không có
  gói phù hợp thì mở trang tải.
