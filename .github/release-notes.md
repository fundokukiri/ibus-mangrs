<!-- version: 1.3.7 -->

Cửa sổ cài đặt tự kiểm bản mới mỗi giờ, tải gói vào thư mục tạm rồi xoá ngay sau khi cài, và cài
xong thì có nút **Khởi động lại MăngRS** để panel cùng bộ gõ dùng bản mới luôn. Nhật ký gỡ lỗi chỉ
còn đúng một tệp.

## Thay đổi

- **Kiểm bản mới mỗi giờ:** trước đây mỗi ngày một lần.
- **Gói cài nằm trong thư mục tạm:** tải về /tmp (thư mục riêng, quyền 700) và xoá ngay khi cài
  xong, không còn để lại trong ~/.cache/ibus-mangrs.
- **Cài xong khởi động lại ngay trong cửa sổ:** hộp thoại _Đã cài xong bản X.Y.Z_ có nút **Khởi động
  lại MăngRS**, chạy ibus restart rồi mở lại cửa sổ. Trước đây phải tự ibus restart, không thì panel
  còn ở bản cũ và bấm vào bị đơ.
- **install-online.sh không còn treo khi chạy bằng sudo/pkexec:** script thôi gọi ibus-daemon -r
  --replace (root không có session bus nên lệnh treo và dựng thêm một daemon thứ hai), chỉ còn in
  nhắc ibus restart.
- **Nhật ký gỡ lỗi chỉ còn một tệp:** quá 25 MB thì tệp bị xoá trắng và ghi lại từ đầu, không sinh
  thêm debug.log.old.
