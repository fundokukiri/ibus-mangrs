# Chính sách bảo mật

**Tiếng Việt** | [English](docs/SECURITY-en.md)

MăngRS là bộ gõ cho IBus. Theo thiết kế, bộ gõ quan sát mọi phím được gõ trong ứng dụng và có thể
chèn văn bản cùng sự kiện phím vào cửa sổ đang hoạt động. Tệp này mô tả mô hình tin cậy áp dụng cho
vị trí đó: bộ gõ được làm những gì, giới hạn ở đâu, và người dùng báo cáo lỗ hổng bằng kênh nào.

| Câu hỏi | Trả lời |
|---|---|
| Báo lỗ hổng ở đâu | [Private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new), **không** mở issue công khai; chi tiết ở [phần Báo cáo lỗ hổng](#báo-cáo-lỗ-hổng) |
| Chạy bằng quyền gì | Quyền của tài khoản đang đăng nhập; không root, không setuid |
| Có kết nối mạng không | Bộ gõ không. Cửa sổ cài đặt thực hiện ba thao tác HTTPS, chỉ khi bạn sử dụng |
| Có gửi chữ bạn gõ đi đâu không | Không. Nhật ký mặc định không ghi chữ đã gõ |
| Chèn được phím gì | Chỉ Backspace và Delete; văn bản luôn đi qua IBus |

## Mô hình tin cậy

Ranh giới tin cậy là **tài khoản người dùng**. Bộ gõ do ibus-daemon khởi chạy với quyền của người
dùng, không bao giờ chạy dưới quyền root và không sử dụng tệp setuid. Bộ gõ không chống được mã chạy cùng tài khoản, vì mã đó vốn có sẵn các kênh mà không bộ gõ nào có thể chặn được: đăng ký
rồi chuyển sang một engine IBus khác, XTEST/XRecord trên X11, AT-SPI trên Wayland, hoặc sửa các
tệp cấu hình trong ~/.config/ibus-mangrs/, vốn được bộ gõ nạp lại trong khoảng một giây.

## Năng lực và giới hạn

| Hành động | Cơ chế | Giới hạn |
|---|---|---|
| Chèn sự kiện phím | /dev/uinput, XTest trên X11, virtual-keyboard của wlroots, libei, RemoteDesktop portal, Mutter RemoteDesktop trên GNOME | Một whitelist chung cho mọi backend: **chỉ Backspace và Delete**. Không đường chèn nào chèn được ký tự |
| Đưa văn bản vào tài liệu | IBus CommitText | Chỉ input context đang có focus |
| Ghi tệp | ~/.config/ibus-mangrs/, ~/.cache/ibus-mangrs/, /tmp/mangrs-updater (gói cài đang chờ, quyền 0700, xoá ngay sau khi cài), tệp xuất từ cửa sổ cài đặt | Không ghi ra ngoài các vị trí này |

Đường libei trên GNOME có trong mã nguồn nhưng không bao giờ được tự động lựa chọn, vì việc dùng nó làm đèn báo chia sẻ màn hình luôn sáng và từng làm sập shell. Đường dùng thực tế là portal, có
yêu cầu cấp quyền ở lần đầu sử dụng. Khi thiếu libei.so.1, bộ gõ vẫn biên dịch và chạy bình
thường, chỉ đường libei không được kích hoạt.

## Mạng, nhật ký và dữ liệu người dùng

Cửa sổ cài đặt là thành phần duy nhất thực hiện kết nối mạng, chỉ với ba thao tác sau và chỉ khi
bạn chủ động sử dụng:

| Thao tác | Gửi đi | Nhận về |
|---|---|---|
| Tải model gợi ý từ | Yêu cầu HTTPS gồm 96 phần tới kho mô hình trên GitHub | Tệp mô hình, được kiểm tra kích thước chính xác 99.999.854 byte và SHA-256 trước khi ghi vào ~/.config/ibus-mangrs/model/ |
| Kiểm tra bản mới | GET https://mangrs.fundoku.io.vn/version.json, tối đa một lần mỗi giờ khi cửa sổ mở và mỗi lần chọn **Kiểm tra ngay** | Số phiên bản, ngoài yêu cầu không gửi thêm dữ liệu |
| Cài bản mới | GET gói cài đặt và SHA256SUMS của bản phát hành tương ứng (SHA256SUMS tải lại mỗi lần) | Gói cài đặt trong /tmp/mangrs-updater, được đối chiếu SHA-256 **trước khi cài**; sai lệch thì hủy và không cài, tệp đã khớp SHA-256 thì dùng lại thay vì tải lại |

Không có mã định danh máy, không telemetry và không truyền văn bản người dùng đã gõ. Nhật ký gỡ
lỗi mặc định tắt và được tạo với quyền 0600. Chỉ mức ghi chữ đã gõ mới có thể chứa chữ bạn gõ vào.

## Quyền truy cập /dev/uinput

Rule 70-uinput.rules đánh dấu thiết bị bằng uaccess để systemd-logind cấp ACL cho tài khoản của
**phiên đang hoạt động** và thu hồi khi phiên kết thúc. Quyền truy cập không đi qua nhóm người
dùng nào.

Các bản cài cũ từng thêm người dùng vào nhóm input, nhóm có thể đọc mọi thiết bị trong
/dev/input/event*, kể cả khi màn hình bị khoá. Bản cài hiện tại gỡ người dùng khỏi nhóm đó và xóa
rule 80-uinput.rules còn sót (udev đọc mọi tệp trong thư mục rules.d, nên rule cũ vẫn giữ quyền qua nhóm song song với rule mới). Module uinput được nạp khi cài đặt và tự nạp lại mỗi lần hệ
thống khởi động thông qua /etc/modules-load.d/uinput.conf.

Thiết bị được mở khi cần và thử lại mỗi hai giây nếu chưa mở được, vì logind có thể cấp ACL sau
khi bộ gõ đã khởi động. Khi không có quyền, Surrounding chuyển sang xóa qua giao thức hoặc gửi
tiếp phím Backspace, Flow chuyển sang Forward Backspace, và không bao giờ lỗi mà không báo. Trên X11, XTest được thử trước nên ACL không phải điều kiện để gõ.

## Rủi ro còn lại đã chấp nhận

1. **ACL là quyền theo tài khoản, không theo tiến trình.** Mọi tiến trình cùng tài khoản đều mở
   được /dev/uinput và tạo thiết bị bàn phím ảo riêng, kể cả chuột.
2. **ACL còn hiệu lực khi phiên bị khoá.** Phím chèn vào có thể tới màn hình khoá hoặc ô nhập mật
   khẩu. Bộ gõ không hoạt động khi không có thao tác viết lại, nhưng khả năng truy cập vẫn tồn tại.
3. **Thao tác viết lại chạy theo cửa sổ đang được chọn.** Giữa các phím có khoảng nghỉ vài mili giây; nếu cửa sổ được chọn thay đổi ở giữa chừng, phần phím còn lại có thể vào nhầm cửa sổ mới. Bộ gõ xác nhận đúng ứng dụng trước khi
   viết lại và hủy thao tác khi không đủ chắc chắn.
4. **Tài khoản bị xâm phạm đồng nghĩa bộ gõ bị xâm phạm.** Cấu hình, tệp thực thi và nhật ký đều
   nằm trong quyền ghi của người dùng theo thiết kế.
5. **X11 không cách ly theo client.** XTEST và XRecord không có ranh giới client, nên các biện
   pháp trong tệp này chỉ có ý nghĩa trên Wayland.

## Tự kiểm tra

```sh
id -nG | tr ' ' '\n' | grep -x input; echo "exit=$?"
head -c 1 /dev/input/event0
getfacl -p /dev/uinput | grep -E 'user:'
for f in /sys/class/input/event*/device/name; do
    n=$(cat "$f" 2>/dev/null)
    case "$n" in *mangrs*) cat "${f%name}capabilities/key";; esac
done
```

Kết quả mong đợi: lệnh đầu tiên cho `exit=1` (không còn thuộc nhóm input), lệnh thứ hai bị từ
chối quyền, lệnh thứ ba liệt kê `user:<tên người dùng>`, và capabilities chỉ chứa bit 14 và 111,
tức Backspace và Delete (800000000000 4000).

## Thu hồi quyền

```sh
sudo rm /etc/udev/rules.d/70-uinput.rules
sudo rm /etc/modules-load.d/uinput.conf
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
ibus restart
```

Khi không có thiết bị, Preedit và Forward Backspace vẫn gõ bình thường.

## Báo cáo lỗ hổng

Mở [private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new)
thay vì issue công khai. Báo cáo nên kèm theo: phiên bản MăngRS, distro và desktop, chế độ hiển
thị đang dùng, và nhật ký với debug_log = true, giữ debug_log_text tắt trừ khi báo cáo cần chữ đã gõ. Xin giữ chi tiết lỗ hổng ở trạng thái riêng tư cho đến khi bản vá được
phát hành, hoặc bên duy trì đồng ý công bố.
