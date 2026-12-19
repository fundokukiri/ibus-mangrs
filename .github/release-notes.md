<!-- version: 1.4.0 -->

Gõ nhanh trong Flow ổn định hơn, một số tính năng thử nghiệm đã thành chính thức và mặc định chờ
ngắn hơn; lỗi phím dấu lặp và giữ phím cũng được sửa.

## Thêm

- **Có thêm tùy chọn thử nghiệm Forward xoá bằng lệnh:** bật trong Thử nghiệm để Forward Backspace
  dùng lệnh xoá của ứng dụng khi nó báo đúng từ đang gõ; mặc định tắt, tắt là như cũ.
- **Có thêm tùy chọn thử nghiệm Chờ ứng dụng xoá xong (Flow):** bật trong Thử nghiệm để lần ghi lại
  chờ ứng dụng báo đã xoá xong, tránh ra chàao; mặc định tắt.

## Thay đổi

- **Đổi dấu không nhấp nháy (Flow) là tính năng chính thức, bật sẵn:** đổi dấu trong Flow hiện đúng
  từ ngay, không còn thấy chữ xoá dở; ứng dụng không gửi vùng chữ vẫn dùng cách cũ.
- **Gợi ý từ khi gõ, Ngôn ngữ gợi ý và Gõ tắt thắng từ tiếng Việt ra khỏi Thử nghiệm:** nằm ở trang
  Gõ tắt & Gợi ý, không cần bật thử nghiệm.
- **Sửa dấu từ đã gõ ra khỏi Thử nghiệm:** nằm ở trang Tùy chỉnh gõ, không cần bật thử nghiệm.
- **Các mốc chờ mặc định được rút ngắn:** nhịp xoá Backspace, chờ dấu, chờ phím ảo và các nhịp Flow
  ngắn hơn; mục ít dùng được ẩn khỏi cửa sổ cài đặt và giá trị cũ vẫn giữ.
- **Mục Chế độ thích ứng và Giữ phím Backspace được ẩn khỏi cửa sổ cài đặt:** cả hai vẫn bật sẵn như
  trước.
- **Giữ phím lặp như bàn phím thường nằm cuối trang Tùy chỉnh gõ, mặc định tắt:** bật lên thì giữ
  phím ra chữ thường thay vì ghép dấu; app không gửi sự kiện nhả phím có thể ra chữ thô khi gõ chậm
  hai lần.

## Sửa lỗi

- **Gõ phím dấu lặp lại khi từ vẫn còn dấu giờ hiện đúng phím ngay:** tieengss ra tieengss, caaujj
  ra caaujj thay vì tiêngs, câuj; Backspace trả lại dấu; push, tungf, pass giữ như cũ.
- **Giữ phím lặp như bàn phím thường không còn mất lặp khi vừa nhấn cùng phím rồi giữ:** nhấn o rồi
  giữ o ra oooo, nhấn oo rồi giữ o vẫn lặp; nhấn đúp o vẫn ra ô.
- **Flow không còn lặp hoặc mất chữ khi đổi dấu, Backspace hay chốt từ thật nhanh:** đường đổi dấu
  một lượt không gửi lệnh xoá khi báo cáo vùng chữ chưa đủ ký tự.
- **Flow không còn mất chữ ở từ đầu sau khi focus vào Chrome hay ứng dụng web:** khi ứng dụng báo
  chữ vừa gõ, dấu được đặt qua đường xoá của ứng dụng, nên aa và as ra đúng từ chữ đầu tiên.
- **Flow không còn thỉnh thoảng ra chàao khi gõ dấu:** gõ chaoff rồi f tiếp theo luôn ra chaof,
  không còn lúc ra chàao.
- **Flow không còn mất dấu khi bấm Enter, Tab hoặc phím xoá ngay sau Backspace:** gõ chaoff,
  Backspace rồi Enter nhanh vẫn ra chào thay vì chao.
- **Đóng từ trong Flow bằng Enter hoặc Tab không còn nhân đôi chữ:** a.m. và tues ra đúng một lần
  thay vì a.m.a.m. hay tuestues.
