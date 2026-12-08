<!-- version: 1.3.5 -->

## Thêm mới

- Bật **Gợi ý từ khi gõ** khi máy chưa có model dự đoán thì cửa sổ cài đặt hỏi và tải giúp, có thanh
  tiến trình và nút **Huỷ**. Trang **Gỡ lỗi** có thêm hàng "Model gợi ý từ" với nút tải riêng, nên
  lỡ bấm "Để sau" vẫn tải lại được.
- Cửa sổ cài đặt báo khi có bản mới: hàng **Giới thiệu** ở thanh bên hiện một biểu tượng tròn màu cyan,
  bấm vào mở hộp thoại **Huỷ** / **Cập nhật ngay**. Tab **Chung** có thêm hàng **Kiểm tra phiên bản
  mới** với nút **Kiểm tra ngay**.
- **Cập nhật ngay** tải đúng gói của máy (`.deb`, `.rpm`, hoặc tarball trên Arch), đối chiếu SHA-256
  với danh sách kiểm tra của bản phát hành rồi mới cài — không cần mở trình duyệt.

## Thay đổi

- Model dự đoán đổi tên thành `mangrs-ngram-v1.1.bin` và chỉ nằm trong
  `~/.config/ibus-mangrs/model/` — bộ gõ không còn đọc `/usr/share/ibus-mangrs/model/` nữa, nên từ
  giờ không bước nào cần root. Máy đã cài bản cũ cần tải model một lần.
- Thư mục `model/` giữ được nhiều phiên bản: bộ gõ dùng bản có số phiên bản cao nhất (`v1.10` thắng
  `v1.9`) và không tự xoá bản cũ.
- `scripts/install.sh` đặt model vào thư mục đó của người chạy sudo; gói Arch chỉ cài bộ gõ, và
  `uninstall.sh` giữ nguyên model lẫn cấu hình của bạn.
- `scripts/install-online.sh` cài gói đã biên dịch của bản mới nhất trước (nhanh, không cần Rust),
  chỉ build từ mã nguồn khi distro không có gói hoặc khi thêm `--source`.
- Trang **Thông tin hệ thống** gọn hơn: "Backend" và "Backend thực tế" gộp thành một hàng, các nhóm
  bỏ tiêu đề để hai cột thẳng mép trên.

## Sửa lỗi

- Hộp thoại tải model không còn treo ở 1/96.
- Huỷ tải model (hoặc chọn "Để sau") thì công tắc **Gợi ý từ khi gõ** tắt lại thay vì bật mà không có
  model.
- `install.sh` không còn để thư mục `~/.config/ibus-mangrs/model` thuộc về root (trước đó hiện ổ khoá
  và chặn việc cập nhật model sau này).
