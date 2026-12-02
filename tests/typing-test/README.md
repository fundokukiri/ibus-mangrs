# typing-test — gõ tự động để test mode

Tool làm đúng một việc: đọc các chuỗi phím từ file text rồi **bấm phím thay bạn**
vào app đang focus, với tốc độ bạn chọn.

Nó **không** đổi mode, **không** sửa `config.toml`, **không** đọc lại chữ. Mode
bạn tự chọn trong cửa sổ cài đặt MăngRS (hoặc menu IBus); chữ đã gõ chỉ được
ghi thêm, không bị xoá.

## Cách dùng nhanh nhất

```sh
cd tests/typing-test
./run.sh            # gõ text.txt, 60ms mỗi phím
./run.sh 120        # 120ms mỗi phím
./run.sh 120,60,20   # gõ lại ở 3 tốc độ
```

Chỉ cần vậy. Binary `typing-test` (473 KB) đã có sẵn trong thư mục; nếu xoá thì
`./run.sh` tự build lại. Thư mục `target/` không cần giữ.

Chọn mode trong cửa sổ cài đặt MăngRS trước, rồi bấm Enter ở đây và click sang
app muốn test: tool đếm ngược 5 giây rồi gõ.

## Chạy trực tiếp binary

```sh
./typing-test --file text.txt --speed 60

Có hai file mẫu:

- `text.txt` — **một dòng duy nhất**, viết liền, không dấu, không xuống hàng (255 phím)
- `cases.txt` — 17 chuỗi rời, có ca Backspace/Enter

```sh
# gõ liền một mạch text.txt với 60ms mỗi phím
./typing-test --file text.txt --speed 60

# gõ lại cùng nội dung ở ba tốc độ, mỗi mốc có nhãn [[60]] trong chữ
./target/release/typing-test --file cases.txt --speeds 120,60,30

# một câu tự nhập
./target/release/typing-test --text "xin chaof" --speed 40

# xem kế hoạch, không gõ gì
./target/release/typing-test --dry-run --file cases.txt --speeds 120,60,30
```

Sau khi bấm chạy: tool đếm ngược 5 giây (`--delay 0` để bỏ), bạn click sang app
muốn test, rồi tool gõ. Trong lúc gõ đừng chuyển cửa sổ — phím đi theo focus.

## Tham số

| Tham số | Ý nghĩa |
| --- | --- |
| `--file <đường dẫn>` | mỗi dòng một chuỗi phím, dòng `#` là chú thích |
| `--text "<phím>"` | một chuỗi phím, dùng được nhiều lần |
| `--speed <ms>` | trễ giữa hai phím (mặc định 60) |
| `--speeds a,b,c` | nhiều mức; gõ lại toàn bộ nội dung ở từng mức |
| `--delay <giây>` | đếm ngược trước khi gõ (mặc định 5) |
| `--newline` | mỗi chuỗi một dòng (mặc định nối liền bằng dấu cách) |
| `--dry-run` | in kế hoạch rồi thoát |
| `--no-compare` | không Ctrl+A/Ctrl+C sau khi gõ xong |

Trong file và `--text`: `\n` = Enter, `\b` = Backspace, `\t` = Tab,
`\\` = dấu gạch chéo ngược.

Nội dung là **phím bạn bấm**, không phải chữ có dấu: muốn ra `chào` thì viết
`chaof`. Ký tự có dấu sẵn trong file sẽ bị bỏ qua (bàn phím thật không gõ được).

## Tool tự kết luận ĐÚNG / SAI sau khi gõ

Gõ xong, tool Ctrl+A → Ctrl+C, đọc clipboard rồi làm hai phép so:

**1. Các mức tốc độ phải ra giống nhau** (mốc chậm nhất là chuẩn):

```
so sánh: mốc 120ms là chuẩn
  60ms: ĐÚNG (giống hệt mốc 120ms)
  20ms: SAI — lệch ở ký tự 87, 120/121 ký tự giống
    chuẩn: cacs cauj cods khoong dduwowngf phoos ngoif
    app:   cacs cauj cods khong dduwowngf phoos ngoif
kết luận: SAI (1 chỗ)
```

**2. So với chữ mong đợi** — bạn viết tay chữ đúng vào một file rồi `--expect`:

```sh
./run.sh 60 --expect text.expect.txt
#   so với chữ mong đợi: ĐÚNG
```

Chưa có file chuẩn thì tạo bằng một lần chạy chậm (nó ghi chữ app nhận được):

```sh
./run.sh 200 --save-expect text.expect.txt   # 200ms/phím, chậm nên chắc chắn đúng
./run.sh 60,20 --expect text.expect.txt      # so các mức nhanh với chuẩn đó
```

## So chi tiết phím gốc

Gõ xong, tool bấm **Ctrl+A → Ctrl+C**, đọc clipboard (`wl-paste`, hoặc `xclip`)
rồi so chữ app nhận được với **đúng chuỗi nó định gõ**:

```
so với chuỗi gốc: 232/255 ký tự giống
  lệch đầu tiên ở ký tự 87
    gốc: chaof caaujj tieengsj vieetj naafy caauj pussh coer
    app: chào cậu tiếng việt này cậu push core
    độ dài: gốc 255 ký tự, app 241 ký tự
```

- `gốc` = phím tool đã bấm; `app` = chữ thật trong app.
- Khác nhau là **bình thường** ở chỗ engine chuyển `chaof` → `chào`; điều cần
  chú ý là **độ dài** và những chỗ mất/thừa hẳn ký tự.
- Chạy lại ở tốc độ chậm hơn: nếu chỗ lệch biến mất thì lỗi do tốc độ.

Bước này chạy **sau khi gõ xong** nên Ctrl+A không xoá gì. Muốn bỏ: `--no-compare`.

## Đọc kết quả

Tool in mỗi chuỗi trước khi gõ:

```
1 chuỗi, 255 phím, 1 mức tốc độ; gõ vào app đang focus, không đổi mode
tốc độ đã đặt: 60ms/phím
gõ sau 5 4 3 2 1 -> chuyển sang app của bạn
  [[120]]  60ms chuỗi1 xin chaof
  60ms chuỗi2 tieengs vieetj
```

Bạn nhìn chữ trong app và tự so: chuỗi nào ra sai (mất chữ, thừa chữ, dấu sai
chỗ) là lỗi của mode đang bật ở tốc độ đó. Chạy lại ở tốc độ chậm hơn để biết
lỗi do tốc độ hay do mode.

## Giới hạn đã biết

- **Dưới ~20ms là không tin được**: đo được là tầng bơm phím làm rơi ký tự ngẫu
  nhiên (nhãn `[[12]]` tới app thành `[[1]]`). Ở tốc độ đó chữ mất không phải
  lỗi engine.
- **Dưới ~40ms thì từ có sửa dấu có thể mất dấu** (Flow): sửa dấu phải xoá vài
  ký tự bằng phím bơm, mà một vòng bơm đo được 30-33ms trên máy này
  (`adapt extra=30 ms=33 why=roundtrip burst=3` trong debug log). Gõ ở 35ms thì
  phím sau tới trước khi cụm xoá đi hết: `tieengs` ra `tiêng`, `dduwowngf` ra
  `đương`, trong khi 150ms ra đúng. Từ **không** cần xoá (`tôi`, `cơm`, `chào`)
  vẫn đúng ở 35ms. Muốn kết quả đáng tin cho mọi từ: dùng >= 60ms.
- **Shift chưa tới được app** trên desktop này: `Xin` ra `xin`, `>>` mất. Nhãn
  của tool vì thế dùng phím thường (`[[60]]`), và nên viết thường trong file.
- Tool không kiểm tra mode đang bật: nếu app của bạn có **app rule** ghim mode
  (xem cửa sổ cài đặt), mode bạn chọn cho app đó có thể bị rule đè.
- Cần quyền đọc/ghi `/dev/uinput` (`ls -l /dev/uinput`).
