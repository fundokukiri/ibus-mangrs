# Changelog

Những thay đổi người dùng cảm nhận được khi gõ và trong cửa sổ cài đặt, mới nhất ở trên. Tệp này là
nguồn cho tab **Bản mới** và thân bài phát hành; bản tiếng Anh ở docs/CHANGELOG-en.md.

Mỗi bản một mục, phân loại **Thêm**, **Thay đổi**, **Sửa lỗi**. Bản đã phát hành không sửa lại.

## [Unreleased]

## [v1.5.3] - 30/12/2026

Bản này sửa nhiều lỗi Flow, Backspace, gợi ý và gõ tắt ở nhịp gõ nhanh, sau dấu câu, với
chữ Việt dựng sẵn và khi trình duyệt hiện gợi ý nội dòng.

### Sửa lỗi

- **Gõ tắt với định dạng giờ hoặc ngày sai:** bộ gõ không còn sập khi mở rộng từ gõ tắt;
  định dạng mặc định được dùng thay.
- **Gợi ý nội dòng của Chrome:** gợi ý sau chữ đã có trên dòng được nhận đúng; chọn gợi ý, mở
  gõ tắt hay đóng mã emoji không còn ăn mất chữ hoặc để lại ký tự thừa.
- **Cách chèn ký tự · khi có gợi ý nội dòng:** vùng gợi ý chỉ được trả một lần trong cùng một
  từ, lần viết lại sau không xoá thêm chữ.
- **Chọn gợi ý sau dấu câu hoặc dấu ngoặc:** từ được thay đúng và giữ nguyên dấu câu, dấu ngoặc
  đứng trước, kể cả khi gõ nhanh ở Flow.
- **Gõ tắt sau dấu câu hoặc dấu ngoặc:** mở rộng đúng ở cả bốn chế độ, mọi nhịp gõ và mọi cách
  hiện gõ tắt; giữ nguyên phần đứng trước và Backspace hoàn tác không xoá mất phần đó.
- **Flow khi gõ nhanh:** Backspace, khôi phục dấu, chọn gợi ý, gõ tắt, phím Enter, Tab hay mũi
  tên và gõ tiếp ngay sau đó không còn mất, lặp hoặc dính chữ ở phần đứng trước từ.
- **Flow sau ký tự số:** Backspace trên dấu câu mở lại đúng từ sau ký tự số, không mở nhầm từ
  cũ hơn và không dính ký tự số vào từ.
- **Flow và Telex W, Telex 2 ở bảng mã cũ:** gõ hai phím w sau dấu câu không còn nhân thành ba
  chữ w.
- **Mở lại từ gõ trực tiếp bằng chữ Việt dựng sẵn:** từ giữ nguyên chữ dựng sẵn khi gõ dấu kết
  thúc hoặc tự khôi phục dấu, không bị đổi thành phím gõ ở Preedit và Flow.
- **Hai dấu cách thành dấu chấm:** xoá chữ sau cụm hai dấu cách rồi gõ dấu cách vẫn tạo dấu
  chấm; dấu chấm gõ tay rồi dấu cách không bị hiểu nhầm thành hai dấu cách.
- **Tự viết hoa đầu câu:** xoá dấu cách ngay sau dấu câu vẫn giữ chữ hoa cho từ tiếp theo.
- **Gợi ý từ sau khi xoá dấu cách cuối từ:** danh sách gợi ý mở lại cho từ vừa khôi phục ở
  Surrounding, Flow và ForwardBackspace.
- **Backspace trên từ vừa khôi phục rồi ghép tiếp:** dấu câu bị xoá mở lại đúng từ và gõ dấu
  tiếp vẫn ghép đúng ở cả bốn chế độ.
- **Gõ tắt hoàn tác nhanh:** hai lần Backspace nhanh sau bản xem trước gõ tắt xoá đúng cả phím
  vừa trả lại.

## [v1.5.2] - 28/12/2026

Bản này thêm mở lại từ bằng trạng thái gốc, lựa chọn hiện gõ tắt và sửa nhiều lỗi
Backspace, Flow, bảng mã cũ.

### Thêm

- **Mở lại từ bằng trạng thái gốc:** thêm lựa chọn bật sẵn để Backspace mở lại từ vừa chốt theo trạng
  thái bamboo-core đã lưu, ở mọi kiểu gõ và mọi chế độ hiển thị.
- **Hiện gõ tắt:** thêm lựa chọn Hiện lại sau xoá để bung lại bản xem trước khi Backspace đưa từ về
  đúng khoá.
- **Hiện gõ tắt:** chọn Hiện tạm trả lại, Hiện luôn giữ hoặc Chờ hết từ.

### Thay đổi

- **Chờ phím ảo quay về:** mặc định 5 ms và tự cộng thêm 5 ms trên thời gian phím ảo trả về đã đo.
- **Tự chốt từ khi ngừng gõ:** mặc định tắt; đặt 0 ms là tắt, không còn công tắc riêng.
- **Xoá dấu bằng Backspace:** bỏ lựa chọn Xóa & nhả phím.
- **Ẩn gạch chân khi cài mới:** bật sẵn cho cài đặt mới.
- **Xoá dấu bằng Backspace:** mặc định chọn Khôi phục dấu.

### Sửa lỗi

- **Gõ tắt sau Backspace:** macro không còn tự mở khi gặp dấu kết từ ngay sau khi Backspace sửa từ; gõ tiếp phím mới thì mở bình thường.
- **VIQR với dấu chấm:** từ gõ tắt như `vn` theo sau dấu `.` mở đúng ở Gạch chân như các chế độ khác.
- **MsLayout với phím tạo chữ:** phím như `!` sau từ gõ tắt không còn cho kết quả khác nhau giữa Gạch chân và các chế độ kia.
- **VNI French với dấu gạch nối:** từ gõ tắt như `vn` theo sau dấu `-` mở đúng ở Gạch chân như các chế độ khác.
- **TelexVniViqr khi Gỡ dấu:** Backspace trong từ có phím dấu như `u?(` gỡ dấu đúng ở Flow như các chế độ khác.
- **VIQR với dấu chấm sau nguyên âm:** dấu chấm thành dấu nặng và huỷ xem trước gõ tắt ở cả bốn chế độ.
- **Tự chốt từ khi ngừng gõ:** giá trị đã đặt không còn bị xoá về 0 khi Tính năng thử nghiệm đang tắt.
- **Hoãn đặt lại khi mất lựa chọn:** giữ từ đang gõ khi cửa sổ mất rồi nhận lại lựa chọn trong thời gian chờ.
- **Cấu hình cũ của Xoá dấu bằng Backspace:** lựa chọn Từng ký tự luôn xoá đúng một ký tự dù config cũ còn cờ nhả phím.
- **Cửa sổ cài đặt không mở lại sau khi mở tùy chỉnh riêng:** mở cửa sổ chính khi bảng tùy chỉnh theo ứng dụng đang chạy.
- **Gõ sai một ký tự rồi xoá:** Backspace khôi phục lại từ có dấu ở các chế độ xoá có khôi phục dấu.
- **Gõ sai một ký tự rồi xoá ở chế độ gạch chân:** từ đã khôi phục không còn bị trả về khoá gõ khi gặp dấu cách hay dấu kết thúc.
- **Từ tiếng Anh rồi Backspace:** từ tiếng Anh có trong bộ từ điển gợi ý không còn bị trả lại thành từ có dấu, Backspace xoá một ký tự như bình thường.
- **Ẩn gạch chân:** tắt mục này thì preedit có gạch chân trở lại trong ứng dụng GTK.
- **Tùy chỉnh riêng theo ứng dụng:** bấm phím tắt lần nữa sau khi đóng bảng không còn mở nhầm cửa sổ cài đặt chính, và bảng mở lại được ngay.
- **Gõ lạc một ký tự sau khi mở lại từ:** Backspace trả lại từ đã mở ở cả bốn chế độ.
- **Từ viết hoa mở lại ở bảng mã cũ:** Backspace rồi gõ tiếp trả lại phím thô đúng chữ hoa ở Gạch chân và Flow.
- **Xoá dòng mới sau khi mở lại từ:** gõ dấu tiếp theo không còn ghép nhầm vào từ cũ.
- **Backspace sau khi gõ lạc phím ở bảng mã cũ:** cụm có dấu (như `chào`) ghép lại đúng ở cả bốn chế độ, không còn giữ phím thô.
- **Backspace trên một ký tự ghép:** chữ như `ư` ở Telex W và bảng mã cũ được ghép lại kể cả khi bộ từ điển coi cụm gốc là từ tiếng Anh.
- **Gỡ dấu trên chuỗi nhiều dấu:** Backspace chỉ gỡ dấu, không còn làm mất một chữ ở Gạch chân.
- **Khôi phục phím sau khi gõ đúp dấu:** Flow trả lại phím dấu ở lần Backspace thứ hai thay vì xoá cả chữ.
- **Viết hoa sau dấu câu khi gặp Tab:** bật tự viết hoa đầu câu thì chữ sau `!` và Tab được viết hoa ở Flow.
- **Chữa dấu về cuối dòng:** từ gõ sau dấu cách không còn bị dính vào từ vừa chữa dấu ở Surrounding.
- **Telex 2 ở bảng mã cũ:** Backspace sau khi gõ lạc phím ghép lại đúng ở Gạch chân như các chế độ khác.

## [v1.5.1] - 24/12/2026

Bản này giữ mặc định tắt cho phím lặp như bàn phím thường và sửa lỗi hiển thị của các hộp thoại cài đặt.

### Thay đổi

- **Giữ phím lặp như bàn phím thường (mặc định tắt):** Flow có báo surrounding vẫn ghép đôi bình thường, còn Flow không báo hoãn nhưng không hiện chữ thô tạm.

## [v1.5.0] - 24/12/2026

Bản này thêm phím tắt mở tùy chỉnh theo ứng dụng, làm gọn Sửa dấu từ đã gõ và sửa nhiều lỗi Backspace, Flow, bảng mã cũ, emoji cùng gõ tắt.

### Thêm

- **Phím tắt mở tùy chỉnh riêng cho ứng dụng:** thêm phím tắt mặc định để trống, gán tổ hợp để mở bảng tùy chỉnh của ứng dụng đang dùng.

### Thay đổi

- **Sửa dấu từ đã gõ còn bốn lựa chọn, thêm Giữ vị trí:** Tắt, Về cuối từ, Về cuối dòng, Giữ vị trí; sửa được khi con trỏ trong hoặc cuối từ.
- **Hai phím tắt theo ứng dụng báo trạng thái extension MăngRS Focus** khi extension chưa cài, đang tắt, cũ hoặc cần đăng xuất.
- **Từ dài không còn bị tách ở mốc 32 phím:** từ dài vẫn ở một composition; Backspace và undo đi xuyên qua mốc cũ.
- **Backspace mở lại từ trước để sửa tiếp ở mọi chế độ:** `tin0`, Backspace, `s` ra `tín`; `chao`, dấu cách, Backspace, `s` ra `cháo`.
- **Gõ hai lần cùng phím ngoặc ra ký tự ngoặc:** `[` ra `ơ`, bấm `[` lần nữa ra `[`; tương tự `]`, `{`, `}`.
- **Gõ tắt hiện ngay ở phím cuối của khoá:** `tks` ra `thanks`, Backspace ra `tk`; khoá ngắn chờ khi có khoá dài hơn.

### Sửa lỗi

- **Bảng mã cũ:** Gạch chân mã hoá đúng ngay khi gõ, kể cả từ dài và sau Backspace; Backspace và gõ tắt khớp độ rộng ký tự.
- **Emoji:** mã khớp và không khớp xử lý đúng, chữ sau mã đã đóng không bị hiểu nhầm thành mã mới.
- **Hai dấu cách thành dấu chấm:** chạy đúng sau chữ VIQR và không mất dấu chấm khi từ sau khôi phục.
- **Backspace và khôi phục từ:** sửa các ca mất chữ, nhân chữ, sai dấu hoặc không ghép tiếp được sau Backspace ở cả bốn chế độ.
- **Flow:** giữ đúng chữ khi gõ nhanh, Backspace qua từ, sau gạch ngang dài, mũi tên, emoji và phím lặp; không còn lặp hoặc mất từ.
- **Tùy chỉnh theo ứng dụng và cài đặt:** sửa dấu, xoá dấu theo app có hiệu lực ngay; đổi lựa chọn áp dụng ngay; bảng Gõ tắt không treo.
- **X11/XIM:** sửa dấu, thứ tự xoá và dấu kết thúc đúng khi ứng dụng không báo vùng chữ.
- **Google Docs:** Backspace sau gõ tắt và hoàn dấu chạy lại ở Surrounding; giữ Backspace xoá nhanh đúng nhịp.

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
