<!-- version: 1.3.5 -->

## Thêm mới

- Bật **Gợi ý từ khi gõ** khi máy chưa có model dự đoán thì cửa sổ cài đặt hỏi và tải giúp, có thanh
  tiến trình và nút **Huỷ**. Trang **Gỡ lỗi** có thêm hàng "Model gợi ý từ" với nút tải riêng, nên
  lỡ bấm "Để sau" vẫn tải lại được.

## Thay đổi

- Model dự đoán đổi tên thành `mangrs-ngram-v1.1.bin` và chỉ nằm trong
  `~/.config/ibus-mangrs/model/` — bộ gõ không còn đọc `/usr/share/ibus-mangrs/model/` nữa, nên từ
  giờ không bước nào cần root. Máy đã cài bản cũ cần tải model một lần.
- Thư mục `model/` giữ được nhiều phiên bản: bộ gõ dùng bản có số phiên bản cao nhất (`v1.10` thắng
  `v1.9`) và không tự xoá bản cũ.
- `scripts/install.sh` đặt model vào thư mục đó của người chạy sudo; gói Arch chỉ cài bộ gõ, và
  `uninstall.sh` giữ nguyên model lẫn cấu hình của bạn.
