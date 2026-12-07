<!--
Nội dung trang phát hành. Sửa tệp này mỗi lần cắt bản: chỉ ghi điều người dùng thấy —
tính năng mới, hành vi đổi, lỗi đã sửa. Không ghi refactor, đổi tên hàm, đổi tên khoá
dịch hay việc chỉnh CI; những thứ đó thuộc về docs/internal/CHANGELOG.md.
Ba mục dưới đây giữ đúng thứ tự Thêm mới, Thay đổi, Sửa lỗi; bỏ mục nào không có nội dung.
-->

## Thêm mới

- Có gói cài sẵn cho Ubuntu 24.04 trở lên, Debian 13 (`ibus-mangrs_1.3.4_amd64.deb`), Fedora 41 trở
  lên (`ibus-mangrs-1.3.4-1.x86_64.rpm`) và một bản chỉ có engine cho Debian 12
  (`ibus-mangrs_1.3.4.bookworm_amd64.deb`), cạnh tarball như trước. Gói tự đăng ký IBus, icon, mục
  ứng dụng và quyền `/dev/uinput`; không kèm model dự phòng đoán (96 MB) nên engine vẫn gõ bình
  thường, chỉ mất phần gợi ý từ.

## Thay đổi

- Trang **Gỡ lỗi** dựng lại thành một cột cài đặt với hai tab **Nhật ký trực tiếp** và **Thông tin hệ
  thống**; danh sách **Kiểm tra nhanh** nói rõ engine, extension, phiên làm việc và cách chèn có
  đang chạy đúng không, và nút **Sao chép báo cáo** mở đầu bằng chính kết quả đó.
- Cửa sổ cài đặt thu hẹp được tới khoảng 440 px, các hàng co theo bề rộng thay vì chui dưới mép cửa
  sổ.
- Báo cáo sao chép không còn khối **Cách tái hiện** để trống, và liên kết **Báo cáo lỗi** mở thẳng
  biểu mẫu báo lỗi thay vì một issue trống.

## Sửa lỗi

- Thẻ trạng thái không còn chỉ nhầm tiến trình engine cũ, nên không báo "Có bản mới" cho một bản cài
  đã cập nhật.
- Tiêu đề nhóm **Dấu & Chính tả** không còn bị trống trên Ubuntu 24.04 và Fedora 41.
