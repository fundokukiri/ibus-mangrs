<!-- version: 1.3.6 -->

Two windows that had drifted apart now agree: the shortcuts picker and the panel's "Thêm" dialog are
the same searchable list with a tick on the chosen row, and an app's own tuning shows every row the
main window shows. Typing in Chrome's address bar stops repeating letters, the "Xoá từng ký tự"
Backspace model deletes one character instead of recomposing the word, and installing no longer
downloads the prediction model by hand — the settings window does it.

## Thêm mới

- Nút **Thêm mục** của menu panel (và **⋯ → Thêm** trong một thư mục hay nhóm chọn) mở hộp thoại có
  **ô tìm kiếm** và các mục chia nhóm; bấm một mục là thêm vào cuối menu, có nút **Hủy** để thoát.
- Hộp thoại **Thêm phím tắt riêng** giờ có cùng hình dạng đó: ô tìm kiếm, danh sách chia nhóm và
  **dấu tích** ở mục đang chọn, nên thấy rõ mình đang gán cho chức năng nào.
- Tùy chỉnh riêng của từng app có đủ ba lựa chọn của hàng **Sửa lỗi gõ trong ô địa chỉ** (Tắt / Xoá
  thẳng / Chèn dấu ·) như cửa sổ chính, và thêm hàng **W thành ư** (Tắt / Trừ đầu từ / Mọi vị trí)
  trước đây thiếu hẳn.
- Hàng **Ngôn ngữ gợi ý** ngay dưới công tắc _Gợi ý từ khi gõ_ với ba lựa chọn: _Cả tiếng Anh và
  tiếng Việt_ (mặc định), _Chỉ tiếng Việt_, _Chỉ tiếng Anh_; hàng này ẩn khi công tắc tắt. Hộp thoại
  riêng của từng ứng dụng cũng có hàng đó, nên đặt riêng được cho một app.

## Thay đổi

- Tắt **Bật thử nghiệm** thì các mục thử nghiệm **biến mất** khỏi hộp thoại tùy chỉnh riêng của app,
  khỏi danh sách chức năng khi thêm phím tắt, khỏi bảng chọn mục của menu panel và khỏi chính menu
  panel — trước đó chúng vẫn nằm đó, chỉ bị làm mờ.
- Trong hộp thoại tùy chỉnh của app, hàng **Ngôn ngữ gợi ý** cũng ẩn khi **Gợi ý từ khi gõ** đang
  tắt.
- Bấm **Kiểm tra ngay** khi không có bản mới giờ mở hộp thoại **Không có cập nhật phiên bản mới**;
  trước đó kết quả là một toast không bao giờ hiện, vì nó được thả vào overlay của trang _Quy tắc_
  chứ không phải trang đang mở. Không kiểm tra được cũng báo bằng hộp thoại.
- Ô tải model báo **phần trăm** (Đang tải model… 43%) thay vì số thứ tự phần.
- Tên các mục trong menu panel lấy đúng tên đang hiện trong cửa sổ cài đặt, nên đổi tên một cài đặt
  trong cửa sổ thì mục menu đổi theo.

## Sửa lỗi

- Cài đặt bằng scripts/install.sh không tải model dự đoán nữa; model được tải trong cửa sổ cài đặt
  (mục mô hình), nên bộ cài hệ thống không ghi gì vào thư mục người dùng.
- **Tùy chỉnh từng app → Nhịp gõ**: "Chờ phím ảo quay về" và "Tự chốt từ khi ngừng gõ" trước đây
  hiện **hai** hàng trùng tên (một hàng chỉ có công tắc, một hàng có ô số); giờ mỗi mốc chỉ còn
  **một hàng** với ô số và công tắc riêng của app — bật thì app dùng giá trị riêng, tắt thì theo giá
  trị chung.
- **Phím tắt riêng**: bỏ "Chờ phím ảo quay về" và "Tự chốt từ khi ngừng gõ" khỏi danh sách hàm gán
  được, vì hai mục này đã có hàng riêng trong tùy chỉnh từng app; menu trên khay vẫn giữ nguyên.
- Chọn "Xóa từng ký tự" ở mục **Xóa dấu bằng backspace**: Backspace giờ xoá đúng **một ký tự** trên
  màn hình, không hoàn lại dấu và không trả lại phím — gõ push rồi Backspace ra pus (trước là pú, vì
  engine ghép lại các phím còn lại thành từ có dấu). Các kiểu "Xoá dấu trước", "Theo Unikey" và "Xoá
  cả chữ" giữ nguyên hành vi.
- Gõ trong **ô địa chỉ** Chrome trên Wayland ra chữ lặp (dđóc thay vì đóc, dđ thay vì đ): bản Chrome
  158.0.8127.107 coi gợi ý của nó là vùng bôi đen, nên lệnh xoá bằng giao thức ăn vào vùng đó chứ
  không ăn vào chữ mình. Giờ engine nhận báo cáo gợi ý theo cả hai hướng và coi đó là bằng chứng chữ
  của mình nằm ở đó; **Xoá thẳng** gửi thêm **một** phím Backspace để xoá phần gợi ý rồi mới xoá
  chữ, còn **Chèn dấu ·** thay vùng gợi ý bằng dấu · rồi xoá như cũ. Chỉ chạy khi **Sửa lỗi gõ trong
  ô địa chỉ** đang bật, và chỉ khi vùng bôi đen đúng là gợi ý (bắt đầu ngay sau chữ mình, kéo tới
  cuối dòng); vùng bôi đen của người dùng không bị đụng tới.
- Bấm **Tạm dừng ghi log** hoặc nút con mắt (ẩn nội dung gõ khi sao chép) làm cửa sổ cài đặt sập:
  hai nút tự ghi config.toml, cửa sổ đọc lại sau nửa giây rồi dựng lại danh sách chế độ gõ dù danh
  sách không đổi, và GTK 4.24 sập khi thay model của một ô chọn đang hiện. Giờ danh sách chỉ được
  dựng lại khi tập chế độ hiển thị thật sự đổi. Lỗi có từ bản 1.3.4 và cũng xảy ra khi một phím tắt
  đổi cấu hình lúc cửa sổ đang mở.
