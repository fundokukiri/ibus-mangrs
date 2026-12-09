<!-- version: 1.3.6 -->

Hai cửa sổ từng lệch nhau giờ dùng chung một danh sách: hộp thoại thêm mục của menu panel và hộp
thoại thêm phím tắt có cùng ô tìm kiếm, chia nhóm và dấu tích ở mục đang chọn; tùy chỉnh riêng của
từng app hiện đủ hàng như cửa sổ chính. Gõ trong ô địa chỉ Chrome không còn lặp chữ, Backspace kiểu
_Xóa từng ký tự_ xoá đúng một ký tự, và cài đặt không còn phải tải model bằng tay.

## Thêm mới

- **Hai hộp thoại cùng một danh sách:** thêm mục cho menu panel và thêm phím tắt riêng dùng chung ô
  tìm kiếm, các mục chia nhóm và dấu tích ở mục đang chọn.
- **Tùy chỉnh từng app đủ hàng:** có cả ba lựa chọn của _Sửa lỗi gõ trong ô địa chỉ_, hàng _W thành
  ư_, hàng _Ngôn ngữ gợi ý_; nhóm _Nhịp gõ_ mỗi mốc chỉ còn một hàng có ô số và công tắc riêng của
  app.

## Thay đổi

- **Model và bộ cài:** install.sh không tải model nữa, model tải trong cửa sổ cài đặt nên bộ cài hệ
  thống không ghi gì vào thư mục người dùng.

## Sửa lỗi

- **Ô địa chỉ Chrome hết lặp chữ:** bản Chrome mới coi gợi ý của nó là vùng bôi đen nên lệnh xoá ăn
  vào đó, sinh ra dđóc thay vì đóc. Cả _Xoá thẳng_ lẫn _Chèn dấu ·_ giờ ra đúng chữ và không đụng
  tới vùng bôi đen của người dùng.
- **Xóa từng ký tự đúng nghĩa:** Backspace xoá đúng một ký tự trên màn hình, không hoàn dấu, không
  trả phím; gõ push rồi Backspace ra pus (trước là pú).
