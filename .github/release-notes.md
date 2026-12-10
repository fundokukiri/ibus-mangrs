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
- **Tải model nhanh hơn:** cửa sổ tải sáu phần cùng lúc thay vì từng phần một, và mỗi phần được thử
  lại một lần trước khi báo lỗi. Trên máy tác giả, 100 MB tải hết khoảng 20 giây thay vì hơn hai
  phút.
- **Gợi ý từ tiếp theo sát ngữ cảnh hơn:** từ mà hai từ vừa gõ thật sự hay đi cùng giờ đứng trên từ
  chỉ chung chung là phổ biến, nên thanh gợi ý bớt đưa ra từ sai. Đo trên bộ dữ liệu kiểm tra của
  model đang phát hành: đúng từ đầu tiên tăng từ 21,24 lên 21,48 phần trăm, đúng trong ba từ đầu từ
  32,01 lên 32,64, đúng trong năm từ đầu từ 37,09 lên 37,96.
- **install-online.sh không còn treo khi chạy bằng sudo/pkexec:** script thôi gọi ibus-daemon -r
  --replace (root không có session bus nên lệnh treo và dựng thêm một daemon thứ hai), chỉ còn in
  nhắc ibus restart.
- **Nhật ký gỡ lỗi chỉ còn một tệp:** quá 25 MB thì tệp bị xoá trắng và ghi lại từ đầu, không sinh
  thêm debug.log.old.
