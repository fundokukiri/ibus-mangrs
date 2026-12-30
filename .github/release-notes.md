<!-- version: 1.5.3 -->

Bản này sửa nhiều lỗi Flow, Backspace, gợi ý và gõ tắt ở nhịp gõ nhanh, sau dấu câu, với chữ Việt
dựng sẵn và khi trình duyệt hiện gợi ý nội dòng.

## Sửa lỗi

- **Gõ tắt với định dạng giờ hoặc ngày sai:** bộ gõ không còn sập khi mở rộng từ gõ tắt; định dạng
  mặc định được dùng thay.
- **Gợi ý nội dòng của Chrome:** gợi ý sau chữ đã có trên dòng được nhận đúng; chọn gợi ý, mở gõ tắt
  hay đóng mã emoji không còn ăn mất chữ hoặc để lại ký tự thừa.
- **Cách chèn ký tự · khi có gợi ý nội dòng:** vùng gợi ý chỉ được trả một lần trong cùng một từ,
  lần viết lại sau không xoá thêm chữ.
- **Chọn gợi ý sau dấu câu hoặc dấu ngoặc:** từ được thay đúng và giữ nguyên dấu câu, dấu ngoặc đứng
  trước, kể cả khi gõ nhanh ở Flow.
- **Gõ tắt sau dấu câu hoặc dấu ngoặc:** mở rộng đúng ở cả bốn chế độ, mọi nhịp gõ và mọi cách hiện
  gõ tắt; giữ nguyên phần đứng trước và Backspace hoàn tác không xoá mất phần đó.
- **Flow khi gõ nhanh:** Backspace, khôi phục dấu, chọn gợi ý, gõ tắt, phím Enter, Tab hay mũi tên
  và gõ tiếp ngay sau đó không còn mất, lặp hoặc dính chữ ở phần đứng trước từ.
- **Flow sau ký tự số:** Backspace trên dấu câu mở lại đúng từ sau ký tự số, không mở nhầm từ cũ hơn
  và không dính ký tự số vào từ.
- **Flow và Telex W, Telex 2 ở bảng mã cũ:** gõ hai phím w sau dấu câu không còn nhân thành ba chữ
  w.
- **Mở lại từ gõ trực tiếp bằng chữ Việt dựng sẵn:** từ giữ nguyên chữ dựng sẵn khi gõ dấu kết thúc
  hoặc tự khôi phục dấu, không bị đổi thành phím gõ ở Preedit và Flow.
- **Hai dấu cách thành dấu chấm:** xoá chữ sau cụm hai dấu cách rồi gõ dấu cách vẫn tạo dấu chấm;
  dấu chấm gõ tay rồi dấu cách không bị hiểu nhầm thành hai dấu cách.
- **Tự viết hoa đầu câu:** xoá dấu cách ngay sau dấu câu vẫn giữ chữ hoa cho từ tiếp theo.
- **Gợi ý từ sau khi xoá dấu cách cuối từ:** danh sách gợi ý mở lại cho từ vừa khôi phục ở
  Surrounding, Flow và ForwardBackspace.
- **Backspace trên từ vừa khôi phục rồi ghép tiếp:** dấu câu bị xoá mở lại đúng từ và gõ dấu tiếp
  vẫn ghép đúng ở cả bốn chế độ.
- **Gõ tắt hoàn tác nhanh:** hai lần Backspace nhanh sau bản xem trước gõ tắt xoá đúng cả phím vừa
  trả lại.
