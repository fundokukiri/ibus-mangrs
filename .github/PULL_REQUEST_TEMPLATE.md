<!--
  Viết ngắn: dưới 800 ký tự. Vấn đề trước, cách sửa sau. Số liệu nào cũng nói đo bằng cách nào.
  Giữ các mục dưới đây, xoá dòng không dùng.
-->

## Mô tả

<!-- Người dùng thấy gì sai, và bạn sửa bằng cách nào. Refactor kèm theo thì tách PR khác. -->

## Loại thay đổi

- [ ] Sửa lỗi
- [ ] Tính năng mới
- [ ] Hiệu năng
- [ ] Tài liệu
- [ ] CI, build hoặc đóng gói

## Liên kết issue

<!-- Fixes #123, hoặc để trống nếu không có. -->

## Ảnh trước / sau

<!-- Chỉ khi đổi giao diện: dán ảnh chụp cửa sổ trước và sau. -->

## Đã kiểm

- [ ] Gate xanh: `./scripts/gui-test.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
- [ ] Sửa lỗi thì có test đỏ trước khi sửa (đã thử đảo lại bản sửa để thấy test đỏ)
- [ ] Chỉ một việc trong PR này, không lẫn refactor hay format ngoài phạm vi
- [ ] Đã rebase lên `dev` mới nhất

## Chưa kiểm

<!-- Bắt buộc điền, kể cả "không có". Ví dụ: chưa thử trên X11; chưa thử trong Chrome; chưa thử bàn phím Telex. -->

<!-- Nếu bạn dùng AI để viết phần nào, giữ dòng dưới: -->
Assisted-by: AI
