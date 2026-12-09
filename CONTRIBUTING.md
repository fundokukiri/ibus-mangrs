# Góp ý và gửi code

Cảm ơn bạn đã bỏ thời gian. File này nói ngắn gọn: gửi cái gì ở đâu, chạy gì trước khi gửi, và
những gì sẽ được hỏi lại khi review.

## Gửi ở đâu

| Bạn có | Đi tới |
|---|---|
| Gõ sai dấu, mất chữ, lặp chữ, không chèn được chữ trong một ứng dụng | **Issue** — biểu mẫu [Báo lỗi gõ](https://github.com/fundokukiri/ibus-mangrs/issues/new/choose) |
| Muốn thêm tính năng, hoặc muốn bàn một hướng làm | **[Discussions](https://github.com/fundokukiri/ibus-mangrs/discussions)** — mẫu `[Ý tưởng]` |
| Câu hỏi cài đặt, cấu hình, cách gõ một từ | **Discussions** — mẫu `[Hỏi]` |
| Lỗ hổng bảo mật | **Không mở issue** — xem [SECURITY.md](SECURITY.md) |
| Một đoạn code đã sửa xong | **Pull request** (xem dưới) |

Báo lỗi gõ mà không có báo cáo từ trang **Gỡ lỗi** thường phải hỏi lại một vòng: bật công tắc ghi
log, gõ lại đúng chỗ lỗi vài lần, rồi bấm **Sao chép báo cáo**. Báo cáo mặc định đã ẩn chữ bạn gõ.

## Dựng và chạy thử

Yêu cầu: Rust stable, GTK4 và libadwaita (bản phát triển), `libdbus-1`. Trên Arch:

```sh
sudo pacman -S --needed base-devel rust gtk4 libadwaita dbus
cargo build --release --features gui          # engine + cửa sổ cài đặt
./target/release/ibus-engine-mangrs -gui      # mở riêng cửa sổ cài đặt
```

Cài vào hệ thống (cần root) thì dùng `sudo ./scripts/install.sh`; script này **không** tải model dự
đoán — cửa sổ cài đặt tải khi bạn bật tính năng gợi ý.

Môi trường đã được chạy thật: **GNOME trên Wayland**. Đường X11 có trong code nhưng chưa từng được
chạy; nếu bạn báo lỗi trên X11, đó là thông tin mới, không phải hồi quy.

## Trước khi gửi pull request

Chạy **gate** — đây là điều kiện để một PR được xem:

```sh
./scripts/gui-test.sh                      # toàn bộ test, trên display ảo tự tạo
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`./scripts/gui-test.sh` mở cửa sổ GTK thật, nên nó dùng một display ảo (broadway) chứ không vẽ lên
màn hình đang dùng. Kết quả gate ghi vào phần mô tả PR.

## Nguyên tắc code

- **Bug fix phải có test tái hiện lỗi trước.** Viết test đỏ trước, sửa cho xanh, và nói rõ trong PR
  rằng bạn đã thử đảo lại bản sửa để thấy test đỏ.
- **Một thay đổi logic cho một commit.** Commit theo Conventional Commits, dòng đầu không quá 72 ký
  tự, nội dung nói người dùng thấy gì thay đổi và tại sao.
- **Code và comment bằng tiếng Anh**; tài liệu người dùng bằng tiếng Việt (bản `-en` khi có cặp).
- **Không panic trong đường gõ phím.** Một panic ở engine làm hỏng việc gõ của cả desktop, không chỉ
  của một ứng dụng.
- **Engine không được biết tới D-Bus.** Phần `engine` phải test được mà không cần daemon; chỉ `server`
  chạm tới IBus.
- **Không log chữ người dùng gõ** trong nhật ký mặc định.
- **Thêm một tuỳ chọn mới là thứ cần bàn trước**, không phải mặc định được nhận: mỗi công tắc là một
  tổ hợp hành vi phải kiểm.
- **Giữ thay đổi nhỏ.** Sửa đúng chỗ hỏng, đừng refactor kèm theo; thay đổi không liên quan nên nằm ở
  PR khác.

## Nội dung một pull request

- Một việc cho một PR. Mô tả ngắn (dưới 800 ký tự), **vấn đề trước, cách sửa sau**, số liệu nào cũng
  phải nói nó được đo bằng cách nào.
- Nói rõ **cái gì chưa được kiểm**: ứng dụng nào, desktop nào, X11 hay Wayland.
- Đổi giao diện thì kèm ảnh chụp cửa sổ sau khi thay đổi.
- Nếu bạn dùng AI để viết, thêm dòng cuối `Assisted-by: AI`.
- Không thêm trailer lạ, không thêm chữ ký tự động vào commit.

## Giấy phép

Dự án phát hành theo **GNU GPL-3.0** ([LICENSE](LICENSE)). Gửi pull request nghĩa là bạn đồng ý phần
mình đóng góp được phát hành theo cùng giấy phép này, và bạn có quyền gửi nó.

Code của bộ gõ khác chỉ dùng để **tham khảo hành vi** — nhiều bộ gõ trong số đó dùng giấy phép khác
(GPL-3, MIT…), nên chép code từ chúng là việc phải hỏi trước.

## Kiên nhẫn

Dự án làm trong thời gian rảnh. PR nhỏ, rõ, có test thường được xem nhanh hơn; PR lớn có thể phải
chờ lâu, và có thể bị đề nghị tách nhỏ.
