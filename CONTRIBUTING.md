# Đóng góp cho MăngRS

**Tiếng Việt** | [English](docs/CONTRIBUTING-en.md)

Tệp này nói gửi cái gì ở đâu, chạy gì trước khi gửi, và những gì sẽ được hỏi lại khi duyệt.

## Nhánh

Nhánh **dev** là nơi phát triển; master chỉ nhận bản đã xong và dùng để phát hành. Gửi pull request
vào **dev**, và rebase lên dev mới nhất trước khi gửi.

Các bước: fork kho mã, tạo nhánh từ dev (fix/ten-loi hay feat/ten-tinh-nang), sửa và commit, rồi mở
pull request vào dev. Nhánh không cần sạch tuyệt đối, người duyệt có thể yêu cầu squash.

## Gửi ở đâu

| Bạn có | Đi tới |
|---|---|
| Gõ sai dấu, mất chữ, lặp chữ, không chèn được chữ trong một ứng dụng | **Issue**, biểu mẫu [Báo lỗi gõ](https://github.com/fundokukiri/ibus-mangrs/issues/new/choose) |
| Muốn thêm tính năng, hoặc muốn bàn một hướng làm | **[Discussions](https://github.com/fundokukiri/ibus-mangrs/discussions)**, mẫu [Ý tưởng] |
| Câu hỏi cài đặt, cấu hình, cách gõ một từ | **Discussions**, mẫu [Hỏi] |
| Lỗ hổng bảo mật | **Không mở issue**, xem [SECURITY.md](SECURITY.md) |
| Một đoạn code đã sửa xong | **Pull request** (xem dưới) |

Báo lỗi gõ nên kèm báo cáo từ trang **Gỡ lỗi** (cách lấy ở [README.md](README.md)); thiếu log thì
phải hỏi lại một vòng mới tái hiện được.

## Dựng và chạy thử

Yêu cầu: Rust stable, GTK4 và libadwaita (bản phát triển), libdbus-1. Trên Arch:

```sh
sudo pacman -S --needed base-devel rust gtk4 libadwaita dbus
```

Biên dịch:

```sh
cargo build --release --features gui
```

Mở riêng cửa sổ cài đặt:

```sh
./target/release/ibus-engine-mangrs -gui
```

Cài vào hệ thống cần root: sudo ./scripts/install.sh. Script này không tải model gợi ý từ; cửa sổ
cài đặt tải khi bạn bật tính năng đó.

Đã thử thật trên **GNOME Wayland**. Đường X11 có trong code nhưng chưa từng được chạy, nên báo lỗi
trên X11 là thông tin mới, không phải hồi quy.

## Trước khi gửi pull request

Chạy ba lệnh sau trước khi gửi; pull request chỉ được duyệt khi cả ba cùng xanh:

```sh
./scripts/gui-test.sh
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

./scripts/gui-test.sh mở cửa sổ GTK thật, nên nó dùng display ảo (broadway) chứ không vẽ lên màn
hình đang dùng. Ghi kết quả vào mô tả pull request.

Cấu trúc code: [docs/ARCHITECTURE-vi.md](docs/ARCHITECTURE-vi.md).

## Nguyên tắc code

- **Sửa lỗi phải kèm test tái hiện lỗi trước.** Viết test đỏ trước, sửa cho xanh, và nói trong PR
  rằng bạn đã thử đảo lại bản sửa để thấy test đỏ.
- **Một thay đổi logic cho một commit.** Conventional Commits, dòng đầu không quá 72 ký tự, phần
  thân nói người dùng thấy gì thay đổi và tại sao.
- **Code và comment bằng tiếng Anh**; tài liệu người dùng bằng tiếng Việt (bản -en khi có cặp).
- **Không panic trong đường gõ phím**: một panic ở bộ gõ làm hỏng việc gõ của cả màn hình nền.
- **Bộ gõ không biết tới D-Bus**: phần engine phải test được mà không cần daemon; chỉ server chạm
  IBus.
- **Không log chữ người dùng gõ** trong nhật ký mặc định.
- **Thêm tuỳ chọn mới là việc cần bàn trước**: mỗi công tắc là một tổ hợp hành vi phải kiểm.
- **Giữ thay đổi nhỏ**: sửa đúng chỗ hỏng, đừng refactor kèm theo.

## Nội dung một pull request

Mẫu có sẵn khi bạn mở PR; các mục đáng chú ý:

- Một việc cho một PR, mô tả dưới 800 ký tự, vấn đề trước cách sửa sau; số liệu nào cũng nói đo bằng
  cách nào.
- Chọn **loại thay đổi** và ghi Fixes #… nếu PR gắn với một issue.
- Nói rõ **cái gì chưa được kiểm**: ứng dụng nào, desktop nào, X11 hay Wayland. Đổi giao diện thì
  dán ảnh trước và sau.
- Dùng AI để viết thì thêm dòng cuối Assisted-by: AI. Không thêm trailer lạ hay chữ ký tự động.

## Giấy phép

Dự án phát hành theo **GNU GPL-3.0** ([LICENSE](LICENSE)). Gửi pull request nghĩa là bạn đồng ý phần
mình đóng góp được phát hành theo cùng giấy phép này, và bạn có quyền gửi nó.

Code của bộ gõ khác chỉ dùng để **tham khảo hành vi**; nhiều bộ gõ dùng giấy phép khác, nên chép
code từ chúng là việc phải hỏi trước.
