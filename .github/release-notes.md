<!-- version: 1.3.8 -->

Backspace ở Flow xoá đúng một ký tự mỗi lần bấm, bốn chế độ hiện từ trả về phím gốc giống nhau, và
gõ tiếng Anh không còn lặp ký tự.

## Thay đổi

- **Hộp thoại tải bản mới có thanh tiến trình:** phần trăm đọc từ meter của curl hoặc wget.
- **Mở cửa sổ cài đặt không chờ lệnh kiểm tra hệ thống:** thông tin máy đọc ở luồng nền.

## Sửa lỗi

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
