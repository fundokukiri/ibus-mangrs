<!-- version: 1.3.6 -->

## Thêm mới

- Hộp thoại **Thêm mục** của menu panel (và **Thêm** trong hộp thoại thêm phím tắt) có **ô tìm kiếm**,
  danh sách chia nhóm và **dấu tích** ở mục đang chọn — hai nơi dùng chung một danh sách nên không
  còn lệch nhau.
- Tùy chỉnh riêng của từng app có đủ ba lựa chọn của hàng **Sửa lỗi gõ trong ô địa chỉ** (Tắt / Xoá
  thẳng / Chèn dấu ·) và hàng **W thành ư** (Tắt / Trừ đầu từ / Mọi vị trí).
- Hàng **Ngôn ngữ gợi ý** ngay dưới công tắc _Gợi ý từ khi gõ_: _Cả tiếng Anh và tiếng Việt_, _Chỉ
  tiếng Việt_, _Chỉ tiếng Anh_; đặt riêng được cho từng app.

## Thay đổi

- Tắt **Bật thử nghiệm** thì các mục thử nghiệm **biến mất** khỏi hộp thoại tùy chỉnh của app, khỏi
  danh sách chức năng khi thêm phím tắt, khỏi bảng chọn mục của menu panel và khỏi chính menu panel.
- Bấm **Kiểm tra ngay** khi không có bản mới mở hộp thoại **Không có cập nhật phiên bản mới** (trước
  đó kết quả không hiện ở đâu cả).
- Cài bằng `scripts/install.sh` không tải model dự đoán nữa; model được tải trong cửa sổ cài đặt, nên
  bộ cài hệ thống không ghi gì vào thư mục người dùng.
- **Phím tắt riêng** không còn hai chức năng "Chờ phím ảo quay về" và "Tự chốt từ khi ngừng gõ" (đã
  có hàng riêng trong tùy chỉnh từng app); menu trên khay vẫn giữ nguyên.
- Tên các mục trong menu panel lấy đúng tên đang hiện trong cửa sổ cài đặt.

## Sửa lỗi

- Gõ trong **ô địa chỉ** Chrome trên Wayland bị lặp chữ (`dđóc` thay vì `đóc`, `dđ` thay vì `đ`): bản
  Chrome mới coi gợi ý của nó là vùng bôi đen nên lệnh xoá ăn vào đó. Cả **Xoá thẳng** và **Chèn dấu
  ·** giờ ra đúng chữ, và không đụng tới vùng bôi đen của người dùng.
- Chọn "Xóa từng ký tự" ở **Xóa dấu bằng backspace**: Backspace xoá đúng một ký tự trên màn hình,
  không hoàn dấu, không trả lại phím — gõ `push` rồi Backspace ra `pus` (trước là `pú`).
- **Tùy chỉnh từng app → Nhịp gõ**: "Chờ phím ảo quay về" và "Tự chốt từ khi ngừng gõ" hiện hai hàng
  trùng tên; giờ mỗi mốc chỉ còn một hàng có ô số và công tắc riêng của app.
- Bấm **Tạm dừng ghi log** hoặc nút con mắt làm cửa sổ cài đặt sập khi đang mở.
