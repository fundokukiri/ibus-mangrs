# Changelog

Những thay đổi người dùng cảm nhận được khi gõ và trong cửa sổ cài đặt, mới nhất ở trên. Tệp này là
nguồn cho tab **Bản mới** và thân bài phát hành; bản tiếng Anh ở docs/CHANGELOG-en.md.

Mỗi bản một mục, phân loại **Thêm**, **Thay đổi**, **Sửa lỗi**. Bản đã phát hành không sửa lại.

## [Unreleased]

### Thêm

- **Phím tắt mở tùy chỉnh riêng cho ứng dụng:** thêm phím tắt mặc định mới, để trống
  sẵn trên trang Phím tắt; gán tổ hợp để mở bảng tùy chỉnh của ứng dụng đang dùng.

### Thay đổi

- **Từ dài không còn bị tách ở mốc 32 phím:** MăngRS dùng bamboo-core local với stack biến đổi
  động, nên từ dài hơn 32 phím vẫn ở một composition, Backspace và undo đi xuyên qua mốc cũ.
- **Báo khi thiếu extension MăngRS Focus:** hai phím tắt theo ứng dụng giờ hiện bảng nhỏ
  tại con trỏ nêu trạng thái extension (chưa cài, đang tắt, cần cập nhật, cần đăng xuất).
- **Gọn lại "Sửa dấu từ đã gõ" còn bốn lựa chọn và thêm Giữ vị trí:** thay năm mục
  cũ bằng Tắt, Về cuối từ, Về cuối dòng, Giữ vị trí; mọi mục đều sửa được khi con trỏ
  trong hoặc cuối từ (bỏ kiểu chỉ sửa ở cuối từ). Giữ vị trí để con trỏ đứng nguyên chỗ
  vừa gõ, ví dụ gõ `chao`, đưa con trỏ vào giữa từ rồi gõ phím dấu thì con trỏ vẫn ở đó.
- **Backspace xoá dấu kết thúc từ mở lại từ trước để sửa tiếp ở mọi chế độ:** gõ
  `tin0`, Backspace, `s` giờ ra `tín` ở cả Preedit, Surrounding, Flow và Forward
  Backspace (trước đây chỉ Flow làm vậy, các chế độ khác ra `tins`); tương tự
  `chao` Space Backspace `s` ra `cháo`.
- **Gõ hai lần cùng phím ngoặc để ra ký tự ngoặc:** khi bật "[ ] thành ơ ư", `[`
  ra `ơ` rồi bấm `[` lần nữa ra `[` (tương tự `]]` ra `]`, `{{` ra `{`, `}}` ra
  `}`), thay vì giữ cả hai phím thô `[[`.
- **Gõ tắt hiện ngay ở phím cuối của khoá, không cần space:** bấm Backspace ngay sau đó trả về
  các phím đã gõ bớt phím cuối, ví dụ `tks` ra `thanks`, Backspace ra `tk`; khoá ngắn chờ khi
  còn khoá dài hơn bắt đầu bằng nó.

### Sửa lỗi

- **Gạch chân commit đúng bảng mã cũ ở từ dài:** từ hơn 32 phím với bảng mã cũ (VNI + VIQR, `dd`
  + 31 `a`) giờ được mã hoá đúng thay vì commit Unicode.
- **Hai dấu cách sau chữ VIQR thành dấu chấm:** Telex, bảng mã VIQR, bật Hai dấu cách: `ar` rồi
  hai dấu cách giờ ra `a?. ` ở cả bốn chế độ thay vì ba chế độ inline ra `a?  `.
- **Mã emoji không khớp giữ đúng phím thô với bảng mã cũ:** Telex, bảng mã VNI, bật Emoji, gõ
  `:aa:` giờ ra `:aa:` ở cả bốn chế độ thay vì Surrounding và Forward ra `:aaa:`.
- **Chữ sau mã emoji đã đóng không bị hiểu nhầm thành mã mới:** bật Emoji, gõ `:ghost:smile:`
  giờ ra `👻smile:` ở cả bốn chế độ thay vì ba chế độ inline ra `😄`.
- **Telex ghép tiếp chữ còn lại sau Backspace:** mặc định, gõ `a`, dấu cách, `lists`, 6
  Backspace rồi `a` giờ ra `â` ở cả bốn chế độ thay vì ba chế độ inline ra `aa`.
- **Backspace thừa không làm sống lại chữ đầu tiên:** bảng mã cũ như TCVN3: `lists`, dấu cách, 7
  Backspace, `j` giờ ra `j` ở cả bốn chế độ thay vì `lj`.
- **Flow xử lý đúng sau khi Backspace qua gạch ngang dài:** Telex 2/W, bật Gạch ngang dài: gõ
  `w--0`, 2 Backspace rồi `w` giờ ra `uw` ở cả bốn chế độ thay vì Flow ra `ưư`.
- **Gỡ dấu trước/Lùi từng phím không tự ghép lại dấu sau Backspace:** Telex mặc định, gõ `useo`,
  dấu cách, 2 Backspace giờ ra `use` ở cả bốn chế độ thay vì ba chế độ inline ra `úe`.
- **Telex 2 và Telex W mở lại đúng từ sau khi Backspace qua nhiều từ:** gõ `hello world`, dấu
  cách, 10 Backspace rồi `s` giờ ra `hé` ở cả bốn chế độ thay vì ba chế độ inline ra `hes`.
- **Flow mở lại đúng từ sau khi Backspace qua nhiều từ:** gõ `toi la nguoi viet`, dấu cách, 12
  Backspace rồi `a` giờ ra `toi lâ` ở cả bốn chế độ thay vì Flow ra `toi laa`.
- **Flow mở lại đúng từ sau khi Backspace qua nhiều từ:** gõ `xin chao ban`, dấu cách, 10
  Backspace rồi `s` giờ ra `xín` ở cả bốn chế độ thay vì Flow ra `xins`.
- **Backspace sau `ddd ` xoá đúng một ký tự với bảng mã VIQR:** gõ `ddd`, dấu cách, 2 Backspace
  rồi `o` giờ ra `do` ở cả bốn chế độ thay vì Gạch chân và Flow ra `o`.
- **Gạch chân giữ đúng bảng mã sau Backspace:** VNI, bảng mã VNI: gõ `ddd`, Backspace, dấu cách
  giờ ra `ñ ` ở cả bốn chế độ thay vì Gạch chân hiện `đ `.
- **Backspace rời từ thô đã nhả vẫn giữ chữ còn lại sống:** sau `owg` và 2 Backspace, gõ `n]`
  giờ ra `on]` ở cả bốn chế độ thay vì ba chế độ inline ra `onư`.
- **Backspace qua từ đã mở lại vẫn mở được từ trước đó:** gõ `xin chao`, dấu cách, 6 Backspace
  rồi `f` giờ ra `xìn` ở cả bốn chế độ thay vì ba chế độ inline ra `xinf`.
- **Backspace qua từ ngắn không ghép được vẫn mở lại từ:** gõ `tool`, dấu cách, 3 Backspace rồi
  `f` giờ ra `tò` ở cả bốn chế độ thay vì ba chế độ inline ra `tof`.
- **Backspace qua từ đã khôi phục vẫn ghép dấu tiếp được:** gõ `uwuw`, dấu cách, 4 Backspace rồi
  `s` giờ ra `ú` ở cả bốn chế độ thay vì ba chế độ inline ra `us`.
- **Flow Backspace trong từ khoá emoji không xoá quá nhiều:** bật Emoji, Backspace Gỡ dấu
  trước/Lùi từng phím: `:aa⌫` giờ ra `:a` ở cả bốn chế độ thay vì Flow còn `:`.
- **Tự viết hoa đầu câu không viết hoa ngược từ cũ sau Backspace:** bật tùy chọn này, gõ `a.b⌫⌫
  ` hoặc `a.b⌫⌫5` giờ ra `a `/`a5` ở cả bốn chế độ, thay vì Flow ra `A `/`A5`.
- **Flow Backspace sau khi khôi phục phím ngoặc giữ chữ đã ghép:** Telex + VIQR + `[ ] thành ơ
  ư` Mọi vị trí: `]d⌫` ra `u+`, `[d⌫` ra `o+` ở cả bốn chế độ thay vì Flow giữ `]`/`[`.
- **Flow giữ hai dấu cách sau khi Backspace xoá từ:** bật Hai dấu cách thành dấu chấm, gõ dấu
  cách, `a`, Backspace, dấu cách giờ ra hai dấu cách ở cả bốn chế độ thay vì Flow ra `. `.
- **Gạch chân hiện đúng bảng mã ngay khi gõ:** với VNI, VIQR hay bảng mã cũ khác, preedit giờ
  hiện bản mã hoá ngay từng phím (`boy1` ra `boyù`, `]` Telex 2 ra `u+`) thay vì chờ chốt từ.
- **Flow Backspace với Telex 2 + VIQR không còn để lại `u` thừa:** gõ `]` hoặc `w` rồi
  Backspace với Lùi từng phím hay Gỡ dấu trước giờ ra rỗng ở cả bốn chế độ, thay vì Flow còn `u`.

- **Flow Backspace bảng mã cũ theo đúng lựa chọn xoá dấu:** Telex + VNI, bảng mã VNI: `boy1`
  Backspace ra `boy` với Xóa & nhả phím, ra `bo` ngay với Xóa & hoàn dấu, kể cả trên relay.
- **Sửa dấu từ đã gõ ở giữa từ trên Chrome/Wayland không còn lệch dấu cách hay nhân chữ:** click
  giữa từ trên X.com rồi gõ phím dấu giờ sửa đúng với cả Về cuối từ, Về cuối dòng và Giữ vị trí.
- **Flow + VIQR + "Gỡ dấu trước" giữ chữ nền khi Backspace:** gõ `os` rồi Backspace giờ ra `o`
  thay vì xoá trắng.
- **Microsoft layout + "Xóa & nhả phím" không lấy chữ số làm phím dấu:** gõ `42` rồi Backspace
  giờ ra `4` thay vì `ô`.
- **Backspace sau khi khôi phục phím thô có ngoặc giữ đúng chữ:** Telex 2 `{a⌫` và Telex + VNI +
  VIQR `aaa[.⌫` giữ đúng chữ hoa và chỉ xoá dấu vừa gõ.
- **Mở lại từ sau Backspace với bảng mã cũ không nhân đôi chữ:** VIQR `u?e⌫6⌫e` ra `u?e`;
  VNI/TCVN3 `ky2 ` Backspace `q` ra `ky2q` ở mọi chế độ.
- **XIM và X11 Flow sửa dấu không lệch chữ:** `a ` Backspace `s` trên XIM ra `á` thay vì `as`;
  Flow trên X11 không còn `caá` cho `các` hay `cạậ` cho `cậu`.
- **X11 không báo vùng chữ giữ đúng thứ tự xoá và dấu kết thúc:** Sublime Text X11 không còn
  lệch chữ, và `life ` không còn thành ` life` sau khi sửa dấu.
- **Flow giữ chữ trước trong loạt gõ nhanh:** `a1a1` không còn ra `a1`, `44z4z` không mất số, và
  `a b c ` không mất `a `.
- **Flow giữ từ đầu khi Backspace sau khi khôi phục phím thô:** `ddnaa⌫` ra `ddna`, và
  `d2a⌫g⌫e⌫⌫d` ra `đ` như các chế độ khác.
- **Flow "Lùi từng phím" và "Gỡ dấu trước" đi đúng phím hình:** `foo⌫` ra `fo`, `4A6⌫` ra `4A`,
  `ccaya⌫` ra `ccay` như các chế độ khác.
- **Flow Backspace với bảng mã cũ xoá đúng ký tự mã hoá:** NFD/VNI/VIQR/Windows 1258 `ef⌫` ra
  trống, `bats⌫e` ra `base`, `ef ` không nhân đôi chữ.
- **Bảng mã cũ giữa từ giữ đúng phím thô:** gõ `sure` với Telex và bảng mã cũ giữ `sure` như
  Gạch chân thay vì ghép `sũe`/`suûe`.
- **Bảng mã cũ giữ dấu ngoặc thô trước từ:** `[aa ` với TCVN3 ra `[© ` thay vì mất `[`.
- **Gạch chân không mở lại từ cũ sau khi từ khác đã chốt:** `g4ixfy` Backspace Backspace `g` ra
  `g4ixg` thay vì `g4igg`.
- **Backspace sau dấu kết thúc mở lại từ khi có phím lạ hoặc dấu số:** `chao ` `h` Backspace
  Backspace `s` ra `cháo`; `ma1 ` Backspace Backspace `r` ra `mả` ở mọi chế độ.
- **Backspace trong từ sau dấu ngoặc thô giữ dấu ngoặc:** `{ier⌫` ra `{ie` thay vì `ie`.
- **Backspace xoá dấu câu không còn tự viết hoa từ sau:** VIQR + tự viết hoa, `?` Backspace
  `chao` ra `chao` thay vì `Chao`.
- **Backspace không ăn ký tự trước từ sau khi khôi phục phím thô:** VNI + ngoặc, `"` `{` `8`
  Backspace `4` Backspace giữ dấu `"`.
- **Flow "Gỡ dấu trước" với từ không phải âm tiết không xoá nguyên âm:** `xuf{⌫` ra `xuƠ` như
  các chế độ khác thay vì `xu`.
- **Flow giữ Backspace đang nhấn không làm mất chữ vừa gõ:** gõ thêm chữ khi Backspace còn nhấn
  ra `câ` thay vì `caâ`.
- **Sửa dấu từ đã gõ hoạt động sau Backspace xoá hết từ mới:** `chào` `a` Backspace `s` ra
  `cháo` thay vì `chàos`; Flow giữ `cháq` khi gõ tiếp.
- **Flow "Gạch ngang dài" và "hai dấu cách" chạy sau phím mũi tên:** `-` Right `-` ra `—` và hai
  dấu cách sau Right vẫn ra `. `.
- **Emoji Telex không còn sót dấu `:`:** `:ghost:` ra `👻` ở mọi chế độ thay vì `:👻`.
- **Gạch chân cập nhật đúng viết hoa đầu câu:** `a!` Backspace ` o` ra `a o`; Microsoft + Flow
  `a ! d` ra `a ! D`.
- **Gạch chân VNI + ngoặc không nhân đôi dấu ngoặc:** `}6⌫} ` ra `}} ` thay vì `}}} `.

- **Sửa dấu đặt riêng cho ứng dụng hoạt động ngay khi quay lại cửa sổ:** mục toàn cục
  Tắt, click vào từ rồi gõ phím dấu giờ sửa được ngay lần đầu thay vì chèn thừa phím dấu.
- **Đổi lựa chọn trong cửa sổ cài đặt có hiệu lực ngay:** chọn lại "Sửa dấu từ đã gõ"
  (hay các mục chọn khác) giờ được ghi vào cấu hình ngay, không phải chuyển sang cửa sổ
  khác rồi quay lại mới dùng được; trước đây từ đầu tiên vẫn theo mục cũ.
- **Sửa dấu từ đã gõ không còn sửa từ khi con trỏ ở đầu từ:** bật "Sửa dấu từ đã
  gõ", đặt con trỏ trước từ (`|chao`) rồi gõ phím dấu giờ ra `schao` như gõ thường;
  chỉ sửa khi con trỏ ở trong từ (với "Trong từ") hoặc ở cuối từ.
- **Backspace sau từ hiện phím thô trong Gạch chân xoá đúng chữ đang thấy:** với
  Telex W và "[ ] thành ơ ư" bật, gõ `ifxj}` rồi Backspace giờ ra `ij` ở mọi chế độ
  thay vì Gạch chân ra `ifxj`.
- **Dấu ngoặc sau khi Backspace mở lại từ không còn khác ở Gạch chân:** với
  "[ ] thành ơ ư" bật, gõ `e][`, Backspace, `]` giờ ra `e]]` ở mọi chế độ thay vì
  Gạch chân ra `e]ư`.
- **Sửa dấu từ đã gõ sau phím mũi tên ở cuối từ hoạt động ở mọi chế độ:** bật
  "Sửa dấu từ đã gõ", gõ `chao`, bấm mũi tên phải ở cuối dòng rồi `s` giờ ra `cháo`
  ở cả Preedit, Surrounding, Flow và Forward Backspace, thay vì ba chế độ kia ra `chaos`.
- **Âm đầu mở rộng không ghép từ có chữ số:** với Microsoft layout và bật "Cả z,
  p, f, j & w", gõ `ja)8` hay `fa)8` giờ giữ phím thô ở cả Preedit như các chế
  độ khác, thay vì Preedit ghép thành `jaĐ8` / `faĐ8`.
- **Âm đầu mở rộng không giữ từ có dấu thanh lạc trên chữ ngoại:** bật "Chỉ f, j
  & w" hay "Cả z, p, f, j & w" cùng "[ ] thành ơ ư", gõ `f}of` giờ trả phím thô
  `f}of` ở cả Preedit như các chế độ khác, thay vì Preedit ghép thành `fỪo`.
- **Từ viết tắt giữ `đ` khi dấu ngoặc phá từ:** với Telex + VNI và "[ ] thành ơ ư"
  bật, gõ `ddm}` hay `ddm{` giờ ra `đm}` / `đm{` ở cả Preedit và Flow như
  Surrounding, thay vì mất `đ` thành `ddm}`.
- **Âm đầu mở rộng chỉ nhận đúng một phụ âm đầu và một nhóm nguyên âm:** bật
  "Cả z, p, f, j & w" với Microsoft layout, gõ `fdfa@h!` hay `pd$iiespa` giờ
  giữ phím thô ở cả Preedit như các chế độ khác, thay vì Preedit ghép thành
  `fdfaÂhĂ` / `pdÔiiespa`.
- **Ngoặc phá từ không ghi dư ký tự:** với "[ ] thành ơ ư" đặt "Mọi vị trí" và
  Telex + VNI, gõ `}}}` giờ ra `}}}` ở cả Surrounding và Forward Backspace,
  thay vì `}}}}`.
- **Gạch ngang dài không xoá từ đứng trước ở Preedit:** với VNI bàn phím Pháp, gõ
  `oy--` giờ ra `oy—` ở mọi chế độ, thay vì Preedit chỉ còn `—`.
- **Âm đầu mở rộng chỉ giữ những âm tiết tiếng Việt thật sự:** bật "Cả z, p, f,
  j & w" rồi gõ `fire` hay `fwjw` giờ trả lại phím thô ở mọi chế độ như
  Preedit, không còn ghép thành `fỉe`/`fụw`; các từ như `zông`, `fưng`, `juán`
  vẫn ghép đúng ở mọi chế độ.
- **Gạch ngang dài ổn định ở mọi chế độ hiển thị:** với VNI bàn phím Pháp và
  "Gạch ngang dài" bật, gõ `--` giờ ra `—` ở cả Preedit, Flow lẫn Surrounding và
  Forward Backspace, thay vì Preedit dư gạch (`—-`) hay Flow giữ `--`.
- **Flow không còn ghi lặp lại từ đã ghép khi ngoặc phá từ:** gõ `ija9[,b` với
  Telex + VNI và "[ ] thành ơ ư" bật giờ ra `ịa9[,b` thay vì `ịa9[ịa9[,b`.
- **Bố cục Microsoft sau từ viết tắt không còn lệch giữa các chế độ hiển thị:** gõ
  `dd{@` hoặc `dd{@x` giờ ra đúng chuỗi phím thô ở mọi chế độ, thay vì Preedit hiện
  `đ{` còn Surrounding/Forward Backspace ra `dd{Â` rồi `dddd{Âx`.
- **Dấu chấm của "hai dấu cách" không còn bị xoá khi từ sau đó trả về phím thô:** gõ
  `a  life ` giờ giữ đúng `a. life ` ở mọi chế độ, thay vì mất cả dấu chấm ở
  Surrounding/Forward Backspace (`alife `).
- **Chữ đứng trước không còn bị xoá khi ngoặc làm đứt từ giữa chừng:** gõ `aior{x`
  (Trừ đầu từ) hay `{h}x` (Mọi vị trí) giữ nguyên cả chuỗi ở mọi chế độ thay vì chỉ
  còn `x`.
- **Ngoặc gõ ở đầu từ với "Trừ đầu từ" không còn bị chữ sau xoá mất:** gõ `{r` giữ đúng
  `{r` (và `{{` giữ đúng hai dấu) ở mọi chế độ, thay vì mất `{` ở Surrounding/Forward
  Backspace hay thêm một `{` ở Preedit.
- **Dấu ngoặc đóng sau từ đã về phím thô không còn làm mất cả từ:** bật "[ ] thành ơ ư" rồi
  gõ `{h}` (hay `a{r}`) giữ nguyên chữ đã gõ, Backspace xoá đúng một ký tự.
- **Tùy chỉnh riêng của ứng dụng có tác dụng với Xóa dấu bằng Backspace và Sửa dấu từ đã gõ:**
  chọn "Xóa & nhả phím" hay "Trong từ, giữ chỗ" cho một app giờ chạy đúng, không theo
  giá trị chung.
- **Gõ tắt khớp theo chữ đang hiện trên màn hình:** khoá `cofee` vẫn mở thành `coffee` khi gõ
  `coffee`, dù bộ gõ hiện `cofee`.
- **Cửa sổ cài đặt không còn treo khi bấm ô tìm kiếm của bảng Gõ tắt ngay sau khi sửa một
  khoá.**
- **Backspace ngay sau khi gõ tắt vừa mở trả về đúng các phím đã gõ:** ví dụ gõ `cofee` ra
  `coffee`, Backspace ra `cofe`, rồi gõ tiếp hoặc xoá tiếp đều đúng; trước đây ra `còe` và lần
  gõ sau bị lệch.
- **Ứng dụng không còn bị đánh dấu nhầm là bỏ qua lệnh xoá:** khi vùng chữ ứng dụng báo về đổi
  kích thước, lần gõ tắt sau không còn rơi sang xoá từng ký tự khi bấm Backspace.
- **Backspace ngay sau khi gõ tắt vừa mở hoạt động lại trên Google Docs:** ở Surrounding và Flow,
  việc xoá bản mở rộng giờ đợi nhả phím rồi mới chạy, nên không còn chèn thêm chữ hoặc để bạn xoá
  từng ký tự.
- **Backspace hoàn dấu hoạt động lại trên Google Docs ở chế độ Surrounding:** sau khi gõ thêm
  phím dấu làm mất dấu (ví dụ `tungf` rồi `f`), bấm Backspace giờ đưa dấu trở lại (`tùng`) thay vì
  chỉ xoá chữ.
- **Giữ Backspace xoá nhanh lại trên Google Docs:** phím lặp ở Preedit, Surrounding và
  ForwardBackspace giờ gửi qua IBus thay vì bơm phím ảo, nên xoá đủ nhịp như Flow thay vì chậm
  khoảng một nửa.

## [v1.4.1] - 20/12/2026

Bản vá nới lại một số mốc chờ mặc định để tránh mất hoặc lặp chữ trên máy chậm.

### Thay đổi

- **Các mốc chờ mặc định được nới lại để tránh mất hoặc lặp chữ trên máy chậm:** chờ sau
  Backspace, chờ viết lại từ, nhịp Flow, hoãn mất lựa chọn và hoàn dấu sau Backspace đều dài hơn
  một chút.

## [v1.4.0] - 20/12/2026

Gõ nhanh trong Flow ổn định hơn, một số tính năng thử nghiệm đã thành chính thức và mặc định chờ
ngắn hơn; lỗi phím dấu lặp và giữ phím cũng được sửa.

### Thêm

- **Có thêm tùy chọn thử nghiệm Forward xoá bằng lệnh:** bật trong Thử nghiệm để Forward
  Backspace dùng lệnh xoá của ứng dụng khi nó báo đúng từ đang gõ; mặc định tắt, tắt là như cũ.
- **Có thêm tùy chọn thử nghiệm Chờ ứng dụng xoá xong (Flow):** bật trong Thử nghiệm để lần
  ghi lại chờ ứng dụng báo đã xoá xong, tránh ra chàao; mặc định tắt.

### Thay đổi

- **Đổi dấu không nhấp nháy (Flow) là tính năng chính thức, bật sẵn:** đổi dấu trong Flow hiện
  đúng từ ngay, không còn thấy chữ xoá dở; ứng dụng không gửi vùng chữ vẫn dùng cách cũ.
- **Gợi ý từ khi gõ, Ngôn ngữ gợi ý và Gõ tắt thắng từ tiếng Việt ra khỏi Thử nghiệm:** nằm ở
  trang Gõ tắt & Gợi ý, không cần bật thử nghiệm.
- **Sửa dấu từ đã gõ ra khỏi Thử nghiệm:** nằm ở trang Tùy chỉnh gõ, không cần bật thử nghiệm.
- **Các mốc chờ mặc định được rút ngắn:** nhịp xoá Backspace, chờ dấu, chờ phím ảo và các nhịp
  Flow ngắn hơn; mục ít dùng được ẩn khỏi cửa sổ cài đặt và giá trị cũ vẫn giữ.
- **Mục Chế độ thích ứng và Giữ phím Backspace được ẩn khỏi cửa sổ cài đặt:** cả hai vẫn bật sẵn
  như trước.
- **Giữ phím lặp như bàn phím thường nằm cuối trang Tùy chỉnh gõ, mặc định tắt:** bật lên thì giữ
  phím ra chữ thường thay vì ghép dấu; app không gửi sự kiện nhả phím có thể ra chữ thô khi gõ chậm
  hai lần.

### Sửa lỗi

- **Gõ phím dấu lặp lại khi từ vẫn còn dấu giờ hiện đúng phím ngay:** tieengss ra tieengss,
  caaujj ra caaujj thay vì tiêngs, câuj; Backspace trả lại dấu; push, tungf, pass giữ như cũ.
- **Giữ phím lặp như bàn phím thường không còn mất lặp khi vừa nhấn cùng phím rồi giữ:** nhấn o rồi
  giữ o ra oooo, nhấn oo rồi giữ o vẫn lặp; nhấn đúp o vẫn ra ô.
- **Flow không còn lặp hoặc mất chữ khi đổi dấu, Backspace hay chốt từ thật nhanh:** đường đổi
  dấu một lượt không gửi lệnh xoá khi báo cáo vùng chữ chưa đủ ký tự.
- **Flow không còn mất chữ ở từ đầu sau khi focus vào Chrome hay ứng dụng web:** khi ứng dụng
  báo chữ vừa gõ, dấu được đặt qua đường xoá của ứng dụng, nên aa và as ra đúng từ chữ đầu tiên.
- **Flow không còn thỉnh thoảng ra chàao khi gõ dấu:** gõ chaoff rồi f tiếp theo luôn ra chaof,
  không còn lúc ra chàao.
- **Flow không còn mất dấu khi bấm Enter, Tab hoặc phím xoá ngay sau Backspace:** gõ chaoff,
  Backspace rồi Enter nhanh vẫn ra chào thay vì chao.
- **Đóng từ trong Flow bằng Enter hoặc Tab không còn nhân đôi chữ:** a.m. và tues ra đúng một
  lần thay vì a.m.a.m. hay tuestues.

## [v1.3.9] - 16/12/2026

Gõ tiếng Anh không còn mất hay sai chữ ở cả bốn chế độ, nhiều lỗi dấu và Backspace trong Flow
được sửa, và các tùy chọn mở rộng hoạt động đúng như mô tả.

### Sửa lỗi

- **Hủy dấu bằng phím lặp lại rồi gõ tiếp không còn làm sai chữ:** gõ dooomday ra doomday thay
  vì đoomay, booomsday ra boomsday, dooomx ra doomx, ddooomday ra đoomday.
- **Bố cục Microsoft giữ số khi số đứng cuối từ, phím Shift ghép được chữ hoa:** trước đây gõ 1.
  ra ă., 3.14 ra ê.14, x1 ra xă, N!NG ra N!NG; giờ số chỉ thành chữ khi đứng trong từ (ti3ng8,
  0i, n1ng), ! @ # $ ) ra Ă Â Ê Ô Đ trong từ (N!NG ra NĂNG, V#T9 ra VỆT).
- **Bấm Cập nhật ngay lần hai không tải lại gói:** gói đã tải nằm trong /tmp/mangrs-updater, khớp mã
  kiểm tra thì cài luôn, cài xong thư mục bị xoá.
- **Thu nhỏ rồi mở rộng cửa sổ không đưa về trang Chung:** cửa sổ giữ đúng trang đang mở.
- **Gõ VNI không còn làm sập bộ gõ:** nguyên âm gõ ngay sau chữ số không có tác dụng (a7a) nằm
  nguyên như đã gõ, ở VNI, Telex VNI và Telex VNI VIQR.
- **Flow không còn mất cả từ khi dấu câu và phím sau nó tới quá nhanh:** gõ chao rồi dấu chấm và
  dấu cách vẫn giữ nguyên cả từ.
- **Gạch ngang dài chạy cả ở Flow:** trước đây gõ hai gạch ngang ở Flow vẫn ra hai gạch, giờ
  ra một gạch dài như các chế độ khác.
- **Từ tiếng Anh viết hoa trả về phím thô ngay như từ viết thường:** trước đây gõ LIFE phải
  chờ dấu cách mới ra LIFE, giờ ra ngay khi gõ xong chữ; PẾT viết hoa cũng ghép như pết.
- **Tự viết hoa đầu câu viết hoa cả sau khi Enter:** trước đây Enter xuống dòng xong chữ đầu
  câu sau vẫn thường. Ở Flow chữ hoa cũng hiện ngay khi gõ, kể cả từ kết thúc bằng Enter.
- **Hai dấu cách thành dấu chấm chạy đúng ở cả bốn chế độ:** Flow trước đây vẫn ra hai dấu cách,
  còn Preedit gõ `a  b  c` ra sai; ba dấu cách giờ ra một dấu chấm rồi hai dấu cách.
- **Bật Âm cuối mở rộng thì g, k, nk, h nhận dấu như ng, c, nh:** trước đây bật lên vẫn ra
  phím thô, giờ gõ nhuwgx ra nhữg, khoks ra khók, minkf ra mìnk.
- **Âm đầu mở rộng thành danh sách chọn bốn mục:** Tắt trả z, p, f, j, w về phím thô như trước;
  Chỉ z & p ghép zông, pún, pết, pắk; Chỉ f, j & w ghép fưng, juán; Cả bốn ghép cả hai.
- **Ở mục Tắt vẫn viết được z, p kiểu tiếng Việt nếu không đụng từ tiếng Anh:** zậy, zụng, ziết,
  zưng, pưởi, pước ghép như đang gõ, còn pest, pens, zest, zoom, pết, pình vẫn ra đúng như gõ.
- **Backspace trong Flow xoá đúng chữ vừa gõ:** bấm sát phím trước không còn xoá lệch sang chữ
  bên cạnh.
- **Gõ tiếng Anh không còn mất chữ khi phím dấu lặp lại ở chỗ khác:** lists ra lists và a.m. ra
  a.m. như đã gõ, thay vì mất một ký tự.
- **Hết từ mà chữ ghép không thành âm tiết Việt thì trả về đúng phím đã gõ:** yes ra yes, ask ra
  ask, died ra died, thay vì ýe, ák, đie.
- **Từ kết thúc bằng phụ âm không phải âm cuối Việt ra đúng ngay, không cần dấu cách:** ask, mask,
  task, dusk.
- **Từ tiếng Anh mà chữ không mở đầu được từ Việt nào thì trả về phím ngay:** guest ra guest,
  guru ra guru, peru ra peru, dyed ra dyed, perest ra perest, cả lúc gõ lẫn lúc gõ dấu cách, ở cả
  Preedit.
- **Gõ tiếng Anh bắt đầu bằng y hiện đúng ngay khi đang gõ:** yes ra yes, myself ra myself, thay vì
  hiện ýe cho tới khi gõ dấu cách.
- **Enter, Tab và phím di chuyển con trỏ cũng trả từ về đúng phím đã gõ:** gõ yes rồi Enter ra yes,
  không còn thành ýe, giống như khi gõ dấu cách.
- **Gõ tiếng Anh có phím dấu bị nuốt giữa từ vẫn ra đúng như đã gõ:** girfriend ra girfriend thay vì
  giriend.
- **Sau một lần Backspace ở Flow, các từ sau không còn kết thúc sai:** gủu, guét, pẻu trở lại guru,
  guest, peru khi gõ dấu cách.
- **Backspace trong từ mà phím lặp đã trả về phím gốc thì cuối từ giữ đúng chữ đang thấy:** gõ
  lists, bấm Backspace, gõ dấu cách ra list thay vì lít, đúng ở cả bốn chế độ hiển thị.
- **Từ bị chuyển thành phím thô rồi bấm Backspace thì từ trở lại:** gõ tùng rồi g, ra tungfg, bấm
  Backspace ra tùng. Đúng cho Xóa & nhả phím, Xóa & hoàn dấu và Xóa đầy đủ.
- **Chọn Lùi từng phím cho Backspace thì Flow cũng lùi từng phím:** hasf rồi Backspace ra há,
  tieengs ra tiêng, không còn ra ha hay tiến như kiểu Xóa & hoàn dấu.
- **"Xóa từng ký tự" xóa đúng một ký tự với những từ như choác, buýt, yéu:** trước đây dấu bị gỡ
  trước nên chữ còn nguyên, giờ ký tự cuối mất đi và dấu ở lại. Chế độ Flow cũng vậy.

## [v1.3.8] - 12/12/2026

Backspace ở Flow xoá đúng một ký tự mỗi lần bấm, bốn chế độ hiện từ trả về phím gốc giống nhau,
và gõ tiếng Anh không còn lặp ký tự.

### Thay đổi

- **Hộp thoại tải bản mới có thanh tiến trình:** phần trăm đọc từ meter của curl hoặc wget.
- **Mở cửa sổ cài đặt không chờ lệnh kiểm tra hệ thống:** thông tin máy đọc ở luồng nền.

### Sửa lỗi

- **Backspace ở Flow xoá ngay từ lần bấm đầu:** mỗi lần bấm xoá đúng một ký tự.
- **Từ trả về phím gốc hiện đúng như đã gõ ở mọi chế độ:** "tues" ra "tues", không còn "túe".
- **Từ đã trả về phím gốc không mất ký tự khi gõ tiếp:** "tirer" giữ nguyên, Flow không lặp chữ.
- **Gõ tiếng Anh không lặp ký tự ở Surrounding và Forward Backspace:** "tired" không ra "tiired".
- **Cập nhật ngay chạy trên máy không có ứng dụng mở gói cài:** tự cài qua pkexec.
- **Không còn mất ký tự đầu từ với ứng dụng bỏ qua lệnh xoá:** chữ còn lại hiện đúng.
- **Tệp model hỏng không còn làm treo bộ gõ:** tệp lỗi bị bỏ qua, gõ tiếp bình thường.
- **Báo cáo lỗi che đủ chữ đã gõ:** che cả các dòng nhật ký ghi chữ thật dưới tên trường khác.
- **Không còn mất từ khi tạm dừng gõ rồi gõ tiếp:** "viet" nghỉ rồi "n" vẫn ra "vietn".
- **Sửa dấu trên từ viết hoa hoạt động lại:** "CHÀO" + "s" ra "CHÁO", + "z" ra "CHAO".
- **VNI và VIQR sửa dấu từ đã commit mà không làm sập phiên:** "hỏi" + "1" ra "hói".
- **Chọn ứng viên với bảng mã VIQR:** commit đúng từ thay vì bị từ chối vì tưởng chữ cũ.
- **Không còn "chaoào" ở ứng dụng chậm áp dụng phím xoá:** chữ chèn chờ phím xoá vào màn hình.
- **Chọn ứng viên giữ đúng chữ hoa/thường đã gõ:** pick trên "CHÀO" commit "CHÀO".
- **Emoji không còn nhảy vào giữa từ ở Flow:** lô chữ vào trước, emoji đứng sau ("cha😀").
- **Flow với bảng mã legacy commit đúng bảng mã:** từ kết thúc, gõ tắt và emoji đều encode.
- **Tải model gợi ý từ an toàn hơn:** đối chiếu mã kiểm tra, model cũ không bị thay khi tải hỏng.
- **Cập nhật qua trình cài hệ thống không báo xong trước:** chỉ báo mới mở gói, Huỷ dừng ngay.
- **Lưu cài đặt không hoàn lại thay đổi từ phím tắt:** giữ cả hai thay đổi.

## [v1.3.7] - 09/12/2026

Cửa sổ cài đặt tự kiểm bản mới mỗi giờ, tải gói vào thư mục tạm rồi xoá sau khi cài, và cài xong có
nút **Khởi động lại MăngRS**.

## [v1.3.6] - 09/12/2026

Gõ trong ô địa chỉ Chrome không còn lặp chữ, Backspace kiểu _Xóa từng ký tự_ xoá đúng một ký tự, và
model gợi ý từ tải ngay trong cửa sổ cài đặt.

### Thêm

- **Hai hộp thoại cùng một danh sách:** thêm mục cho menu panel và thêm phím tắt dùng chung ô tìm
  kiếm, chia nhóm và dấu tích.
- **Tùy chỉnh từng app đủ hàng:** có đủ ba lựa chọn sửa ô địa chỉ, hàng _W thành ư_ và _Ngôn ngữ
  gợi ý_.

### Thay đổi

- **Model và bộ cài:** install.sh không tải model nữa, model tải trong cửa sổ cài đặt.

### Sửa lỗi

- **Ô địa chỉ Chrome hết lặp chữ:** "dđóc" trở lại "đóc", không đụng vùng bôi đen của người dùng.
- **Xóa từng ký tự đúng nghĩa:** Backspace xoá đúng một ký tự, "push" ra "pus".

## [v1.3.5] - 08/12/2026

Model gợi ý từ chuyển sang thứ cửa sổ tự tải, không cần root, và cửa sổ có thêm nút kiểm tra cập
nhật.

### Thêm

- **Model ngay trong cửa sổ:** bật _Gợi ý từ khi gõ_ là cửa sổ hỏi và tải model, có thanh tiến trình
  và nút huỷ.
- **Không cần root cho model:** model nằm trong ~/.config/ibus-mangrs/model/, tên tệp có số phiên
  bản.
- **Kiểm tra cập nhật:** biểu tượng ở hàng **Giới thiệu** khi có bản mới, và nút _Kiểm tra ngay_ ở
  tab **Chung**.

### Thay đổi

- **Cài nhanh hơn:** install-online.sh lấy gói đã biên dịch trước, chỉ build khi cần.

### Sửa lỗi

- **Hộp thoại tải model không còn treo ở 1/96:** huỷ tải thì công tắc gợi ý tắt lại.

## [v1.3.4] - 07/12/2026

Trang **Gỡ lỗi** chỉ đúng tiến trình engine đang gõ, cửa sổ cài đặt thu hẹp được, và mỗi bản có thêm
gói .deb và .rpm.

### Thêm

- **Kiểm tra nhanh:** năm hàng chấm màu báo engine, extension, phiên wayland/X11, cách chèn và bản
  mới.
- **Gói cài sẵn:** thêm .deb cho Ubuntu 24.04+ và .rpm cho Fedora 41+ bên cạnh tệp tar.gz.

### Sửa lỗi

- **Trang Gỡ lỗi chỉ đúng engine đang gõ:** PID đúng, không còn báo "Có bản mới" sau khi vừa cài.
- **Hai hàng tiêu đề nhóm không còn trống trên Ubuntu 24.04 và Fedora 41:** chữ "Dấu & Chính tả"
  không bị hiểu là markup.

## [v1.3.3] - 07/12/2026

Model gợi ý từ tách sang repo riêng nên mã nguồn tải về nhẹ đi rất nhiều, và gõ tiếng Anh ổn định
hơn.

### Thay đổi

- **Cài đặt gọn hơn:** mã nguồn tải về còn khoảng 1,6 MB thay vì gần 96 MB, install.sh tự tải model.

### Sửa lỗi

- **Gõ tiếng Anh:** "life" không còn ra "lìe", xoá cả từ rồi gõ tiếp không còn dính dấu.
- **Flow, Surrounding, Forward Backspace:** hết đảo chữ trong URL, mất phần vừa gõ, mất chữ cái đầu
  sau khi bị nuốt phím xoá.

## [v1.3.2] - 05/12/2026

Giữ phím thì ra chữ thô thay vì ghép dấu, Backspace sau phím dấu lấy lại phím đó, và gõ không còn
xuống cấp thành chữ thô cho tới lần ibus restart.

### Thêm

- **Giữ phím:** phím giữ stream chữ thô, space không viết lại chữ đang giữ, Backspace xoá một chữ.

### Thay đổi

- **Bỏ hai công tắc chưa bao giờ có tác dụng:** _Giữ từ khi gõ thêm phím_ và _Từ điển của tôi_.

### Sửa lỗi

- **Backspace sau phím dấu lấy lại phím đó:** u e s rồi Backspace ra "ue", không còn "ú".
- **Flow hết lặp chữ và hết mất chữ:** cùng một từ ra cùng kết quả dù gõ nhanh hay chậm.
- **Gõ không còn xuống cấp tới lúc ibus restart:** engine chỉ kết luận app nuốt lệnh xoá khi thấy
  cùng một báo cáo hai lần liền.

## [v1.3.1] - 02/12/2026

_Sửa dấu từ đã gõ_ vào trang **Thử nghiệm**: bấm phím dấu để sửa dấu của từ đã có trên màn hình, và
mỗi app giữ được bản sao riêng của bảng _Tùy chỉnh gõ_.

### Thêm

- **Sửa dấu từ đã gõ:** sửa dấu của từ đã gõ ngay tại chỗ, không phải xoá rồi gõ lại.
- **Mỗi app một bảng Tùy chỉnh gõ:** luật của app mang được bản sao riêng của cả bảng.

### Thay đổi

- **Hai công tắc khôi phục gộp thành một:** _Khôi phục từ không phải tiếng Việt_.
- **Xóa dấu bằng Backspace** có thêm lựa chọn thứ tư, _Xóa cả chữ, hoàn dấu_.

### Sửa lỗi

- **Flow:** Backspace hoàn lại dấu vừa bỏ và gõ lại từ giống các chế độ khác.
- **Ô địa chỉ trình duyệt:** phần sửa lỗi gõ trong ô địa chỉ bật sẵn.
