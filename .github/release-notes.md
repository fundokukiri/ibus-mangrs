<!-- version: 1.3.9 -->

Gõ tiếng Anh không còn mất hay sai chữ ở cả bốn chế độ, nhiều lỗi dấu và Backspace trong Flow được
sửa, và các tùy chọn mở rộng hoạt động đúng như mô tả.

## Sửa lỗi

- **Hủy dấu bằng phím lặp lại rồi gõ tiếp không còn làm sai chữ:** gõ dooomday ra doomday thay vì
  đoomay, booomsday ra boomsday, dooomx ra doomx, ddooomday ra đoomday.
- **Bố cục Microsoft giữ số khi số đứng cuối từ, phím Shift ghép được chữ hoa:** trước đây gõ 1. ra
  ă., 3.14 ra ê.14, x1 ra xă, N!NG ra N!NG; giờ số chỉ thành chữ khi đứng trong từ (ti3ng8, 0i,
  n1ng), ! @ # $ ) ra Ă Â Ê Ô Đ trong từ (N!NG ra NĂNG, V#T9 ra VỆT).
- **Bấm Cập nhật ngay lần hai không tải lại gói:** gói đã tải nằm trong /tmp/mangrs-updater, khớp mã
  kiểm tra thì cài luôn, cài xong thư mục bị xoá.
- **Thu nhỏ rồi mở rộng cửa sổ không đưa về trang Chung:** cửa sổ giữ đúng trang đang mở.
- **Gõ VNI không còn làm sập bộ gõ:** nguyên âm gõ ngay sau chữ số không có tác dụng (a7a) nằm
  nguyên như đã gõ, ở VNI, Telex VNI và Telex VNI VIQR.
- **Flow không còn mất cả từ khi dấu câu và phím sau nó tới quá nhanh:** gõ chao rồi dấu chấm và dấu
  cách vẫn giữ nguyên cả từ.
- **Gạch ngang dài chạy cả ở Flow:** trước đây gõ hai gạch ngang ở Flow vẫn ra hai gạch, giờ ra một
  gạch dài như các chế độ khác.
- **Từ tiếng Anh viết hoa trả về phím thô ngay như từ viết thường:** trước đây gõ LIFE phải chờ dấu
  cách mới ra LIFE, giờ ra ngay khi gõ xong chữ; PẾT viết hoa cũng ghép như pết.
- **Tự viết hoa đầu câu viết hoa cả sau khi Enter:** trước đây Enter xuống dòng xong chữ đầu câu sau
  vẫn thường. Ở Flow chữ hoa cũng hiện ngay khi gõ, kể cả từ kết thúc bằng Enter.
- **Hai dấu cách thành dấu chấm chạy đúng ở cả bốn chế độ:** Flow trước đây vẫn ra hai dấu cách, còn
  Preedit gõ `a  b  c` ra sai; ba dấu cách giờ ra một dấu chấm rồi hai dấu cách.
- **Bật Âm cuối mở rộng thì g, k, nk, h nhận dấu như ng, c, nh:** trước đây bật lên vẫn ra phím thô,
  giờ gõ nhuwgx ra nhữg, khoks ra khók, minkf ra mìnk.
- **Âm đầu mở rộng thành danh sách chọn bốn mục:** Tắt trả z, p, f, j, w về phím thô như trước; Chỉ
  z & p ghép zông, pún, pết, pắk; Chỉ f, j & w ghép fưng, juán; Cả bốn ghép cả hai.
- **Ở mục Tắt vẫn viết được z, p kiểu tiếng Việt nếu không đụng từ tiếng Anh:** zậy, zụng, ziết,
  zưng, pưởi, pước ghép như đang gõ, còn pest, pens, zest, zoom, pết, pình vẫn ra đúng như gõ.
- **Backspace trong Flow xoá đúng chữ vừa gõ:** bấm sát phím trước không còn xoá lệch sang chữ bên
  cạnh.
- **Gõ tiếng Anh không còn mất chữ khi phím dấu lặp lại ở chỗ khác:** lists ra lists và a.m. ra a.m.
  như đã gõ, thay vì mất một ký tự.
- **Hết từ mà chữ ghép không thành âm tiết Việt thì trả về đúng phím đã gõ:** yes ra yes, ask ra
  ask, died ra died, thay vì ýe, ák, đie.
- **Từ kết thúc bằng phụ âm không phải âm cuối Việt ra đúng ngay, không cần dấu cách:** ask, mask,
  task, dusk.
- **Từ tiếng Anh mà chữ không mở đầu được từ Việt nào thì trả về phím ngay:** guest ra guest, guru
  ra guru, peru ra peru, dyed ra dyed, perest ra perest, cả lúc gõ lẫn lúc gõ dấu cách, ở cả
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
