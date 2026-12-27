<!-- version: 1.5.2 -->

Bản này thêm mở lại từ bằng trạng thái gốc, lựa chọn hiện gõ tắt và sửa nhiều lỗi Backspace, Flow,
bảng mã cũ.

## Thêm

- **Mở lại từ bằng trạng thái gốc:** thêm lựa chọn bật sẵn để Backspace mở lại từ vừa chốt theo
  trạng thái bamboo-core đã lưu, ở mọi kiểu gõ và mọi chế độ hiển thị.
- **Hiện gõ tắt:** thêm lựa chọn Hiện lại sau xoá để bung lại bản xem trước khi Backspace đưa từ về
  đúng khoá.
- **Hiện gõ tắt:** chọn Hiện tạm trả lại, Hiện luôn giữ hoặc Chờ hết từ.

## Thay đổi

- **Chờ phím ảo quay về:** mặc định 5 ms và tự cộng thêm 5 ms trên thời gian phím ảo trả về đã đo.
- **Tự chốt từ khi ngừng gõ:** mặc định tắt; đặt 0 ms là tắt, không còn công tắc riêng.
- **Xoá dấu bằng Backspace:** bỏ lựa chọn Xóa & nhả phím.
- **Ẩn gạch chân khi cài mới:** bật sẵn cho cài đặt mới.
- **Xoá dấu bằng Backspace:** mặc định chọn Khôi phục dấu.

## Sửa lỗi

- **Gõ tắt sau Backspace:** macro không còn tự mở khi gặp dấu kết từ ngay sau khi Backspace sửa từ;
  gõ tiếp phím mới thì mở bình thường.
- **VIQR với dấu chấm:** từ gõ tắt như `vn` theo sau dấu `.` mở đúng ở Gạch chân như các chế độ
  khác.
- **MsLayout với phím tạo chữ:** phím như `!` sau từ gõ tắt không còn cho kết quả khác nhau giữa
  Gạch chân và các chế độ kia.
- **VNI French với dấu gạch nối:** từ gõ tắt như `vn` theo sau dấu `-` mở đúng ở Gạch chân như các
  chế độ khác.
- **TelexVniViqr khi Gỡ dấu:** Backspace trong từ có phím dấu như `u?(` gỡ dấu đúng ở Flow như các
  chế độ khác.
- **VIQR với dấu chấm sau nguyên âm:** dấu chấm thành dấu nặng và huỷ xem trước gõ tắt ở cả bốn chế
  độ.
- **Tự chốt từ khi ngừng gõ:** giá trị đã đặt không còn bị xoá về 0 khi Tính năng thử nghiệm đang
  tắt.
- **Hoãn đặt lại khi mất lựa chọn:** giữ từ đang gõ khi cửa sổ mất rồi nhận lại lựa chọn trong thời
  gian chờ.
- **Cấu hình cũ của Xoá dấu bằng Backspace:** lựa chọn Từng ký tự luôn xoá đúng một ký tự dù config
  cũ còn cờ nhả phím.
- **Cửa sổ cài đặt không mở lại sau khi mở tùy chỉnh riêng:** mở cửa sổ chính khi bảng tùy chỉnh
  theo ứng dụng đang chạy.
- **Gõ sai một ký tự rồi xoá:** Backspace khôi phục lại từ có dấu ở các chế độ xoá có khôi phục dấu.
- **Gõ sai một ký tự rồi xoá ở chế độ gạch chân:** từ đã khôi phục không còn bị trả về khoá gõ khi
  gặp dấu cách hay dấu kết thúc.
- **Từ tiếng Anh rồi Backspace:** từ tiếng Anh có trong bộ từ điển gợi ý không còn bị trả lại thành
  từ có dấu, Backspace xoá một ký tự như bình thường.
- **Ẩn gạch chân:** tắt mục này thì preedit có gạch chân trở lại trong ứng dụng GTK.
- **Tùy chỉnh riêng theo ứng dụng:** bấm phím tắt lần nữa sau khi đóng bảng không còn mở nhầm cửa sổ
  cài đặt chính, và bảng mở lại được ngay.
- **Gõ lạc một ký tự sau khi mở lại từ:** Backspace trả lại từ đã mở ở cả bốn chế độ.
- **Từ viết hoa mở lại ở bảng mã cũ:** Backspace rồi gõ tiếp trả lại phím thô đúng chữ hoa ở Gạch
  chân và Flow.
- **Xoá dòng mới sau khi mở lại từ:** gõ dấu tiếp theo không còn ghép nhầm vào từ cũ.
- **Backspace sau khi gõ lạc phím ở bảng mã cũ:** cụm có dấu (như `chào`) ghép lại đúng ở cả bốn chế
  độ, không còn giữ phím thô.
- **Backspace trên một ký tự ghép:** chữ như `ư` ở Telex W và bảng mã cũ được ghép lại kể cả khi bộ
  từ điển coi cụm gốc là từ tiếng Anh.
- **Gỡ dấu trên chuỗi nhiều dấu:** Backspace chỉ gỡ dấu, không còn làm mất một chữ ở Gạch chân.
- **Khôi phục phím sau khi gõ đúp dấu:** Flow trả lại phím dấu ở lần Backspace thứ hai thay vì xoá
  cả chữ.
- **Viết hoa sau dấu câu khi gặp Tab:** bật tự viết hoa đầu câu thì chữ sau `!` và Tab được viết hoa
  ở Flow.
- **Chữa dấu về cuối dòng:** từ gõ sau dấu cách không còn bị dính vào từ vừa chữa dấu ở Surrounding.
- **Telex 2 ở bảng mã cũ:** Backspace sau khi gõ lạc phím ghép lại đúng ở Gạch chân như các chế độ
  khác.
