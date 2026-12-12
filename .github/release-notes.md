<!-- version: 1.3.8 -->

Backspace ở chế độ Flow xoá đúng một ký tự mỗi lần bấm, bốn chế độ hiện từ trả về phím gốc giống
nhau và gõ tiếng Anh không còn lặp ký tự. Hộp thoại cập nhật hiện tiến độ tải và không còn dừng chết
trên máy thiếu trình cài gói.

## Thay đổi

- **Hộp thoại tải bản mới có thanh tiến trình:** phần trăm đọc từ meter của curl hoặc wget khi đang
  tải, thay cho một dòng chữ tĩnh.
- **Mở cửa sổ cài đặt không chờ lệnh kiểm tra hệ thống:** các thông tin về máy và engine được đọc ở
  luồng nền sau khi cửa sổ hiện, và mỗi lệnh kiểm tra có hạn chờ riêng.

## Sửa lỗi

- **Backspace ở chế độ Flow xoá ngay từ lần bấm đầu:** từ bản hiện phím gốc ở ba chế độ gõ trực
  tiếp, Backspace trong Flow đi qua lệnh chèn phím xoá mà ứng dụng nhận qua bộ gõ không thực thi,
  nên phải bấm vài lần mới mất một chữ ("user" rồi bấm năm lần chỉ mất một ký tự). Giờ Flow chuyển
  thẳng phím cho ứng dụng như trước, mỗi lần bấm xoá đúng một ký tự.
- **Từ trả về phím gốc hiện đúng như đã gõ ở mọi chế độ:** trước đây chỉ Preedit hiện đúng, còn
  Surrounding, Flow và Forward Backspace hiện chữ đã ghép dấu ("tues" ra "túe", "user" ra "ủe") cho
  tới khi bấm dấu cách. Giờ bốn chế độ giống nhau. Backspace trong những từ đó xoá đúng ký tự đang
  thấy ("ues" + Backspace ra "ue"), với cả hai lựa chọn ở mục xoá dấu.
- **Từ đã trả về phím gốc không còn mất ký tự khi gõ tiếp:** phím dấu gõ sau đó bị áp lên chữ đã trả
  về nên từ ngắn đi ("tirer" ra "tier" ở Preedit và Flow), riêng Flow còn lặp ký tự giữa từ cho tới
  khi dấu cách viết lại cả từ. Giờ cả bốn chế độ giữ đúng các phím đã gõ.
- **Không còn lặp ký tự khi gõ tiếng Anh ở chế độ Surrounding và Forward Backspace:** gõ một từ
  tiếng Anh mà bộ gõ phải trả về phím gốc giữa từ rồi gõ tiếp thì chữ ra lặp một ký tự ("tired"
  thành "tiired", "pixel" thành "piixel"). Giờ từ ra đúng như đã gõ.
- **Cập nhật ngay chạy được trên máy không có ứng dụng mở gói cài:** trên máy không đăng ký trình
  cài cho gói .deb hoặc .rpm, bản trước dừng ở lỗi "No application is registered as handling this
  file" sau khi tải xong. Giờ MăngRS thử mở trình cài của hệ thống trước, và khi máy không có, tự
  cài gói qua pkexec bằng apt-get, dnf, zypper hoặc yum với lời nhắc mật khẩu như thường lệ.
- **Không còn mất ký tự đầu từ với ứng dụng bỏ qua lệnh xoá:** gõ xong xoá một chữ trong ứng dụng
  không thực hiện lệnh xoá của giao thức, phần chữ còn lại hiện đúng như ở ứng dụng thường thay vì
  mất ký tự đầu.
- **Tệp model hỏng không còn làm treo bộ gõ:** tệp gợi ý từ bị lỗi khi tải được nhận diện và bỏ qua
  ngay, bộ gõ gõ tiếp bình thường thay vì đứng hình tới khi khởi động lại.
- **Báo cáo lỗi che đủ chữ đã gõ:** nút sao chép báo cáo nay che cả những dòng nhật ký ghi chữ thật
  dưới các tên trường khác, không chỉ hai trường cũ.
- **Không còn mất từ khi tạm dừng gõ rồi gõ tiếp:** dừng gõ giữa từ đủ lâu khiến từ được commit âm
  thầm và chữ gõ tiếp viết đè lên ("viet", nghỉ, "n" cho ra "n" thay vì "vietn"). Giờ từ được giữ
  lại nguyên vẹn như đã gõ.
- **Sửa dấu trên từ viết hoa hoạt động lại:** từ gõ bằng Caps Lock trước đây bỏ qua mọi phím sửa dấu
  một cách âm thầm, kể cả phím bỏ dấu ("CHÀO" + "z" vẫn giữ nguyên dấu), vì engine so phím chữ
  thường với chữ hoa ứng dụng báo về. Giờ "CHÀO" + "s" ra "CHÁO" và "CHÀO" + "z" ra "CHAO".
- **Bộ gõ VNI và VIQR sửa dấu từ đã commit mà không làm sập phiên:** phím dấu của hai bộ gõ này là
  chữ số và dấu câu, phép xoá đi tính thiếu một ký tự và gửi lệnh xoá vượt phạm vi, mutter bỏ cuộc
  và kéo cả phiên GNOME theo. Giờ "hỏi" + "1" ra "hói" thay vì "1hói" hoặc mất phiên.
- **Chọn ứng viên trên dải gợi ý với bảng mã VIQR:** độ dài từ đã encode khác từ Unicode ("víe"
  thành "vi'e"), phép kiểm hoá chống chữ cũ từ chối mọi từ có dấu và phím số rơi thẳng vào văn bản.
  Giờ chọn ứng viên commit đúng từ.
- **Không còn "chaoào" ở ứng dụng chậm áp dụng phím xoá:** chữ chèn của đường từng phím từng vượt
  lên trước các phím xoá của chính nó (tìm kiếm GNOME Shell, trình đầu X11); giờ phép chèn chờ bằng
  chứng các phím xoá đã vào màn hình, và khi phím xoá bị nuốt thì từ giữ nguyên dạng đã gõ thay vì
  hỏng chữ.
- **Chọn ứng viên trên dải gợi ý giữ đúng chữ hoa/thường đã gõ:** ứng viên lấy từ bảng từ vựng dạng
  chữ thường, nên pick trên từ đang soạn "CHÀO" hoặc "Chào" commit "chào" mất sạch kiểu chữ. Giờ
  pick mang theo quy luật chữ của từ đang soạn.
- **Emoji không còn nhảy xen vào giữa từ ở chế độ Flow:** bấm menu emoji ngay sau khi gõ, khi lô chữ
  cuối chưa kịp vào app, biểu tượng cảm xúc bị chèn trước phần chữ còn treo ("😀cha"). Giờ lô chữ
  land trước rồi emoji đứng sau ("cha😀").
- **Chế độ Flow với bảng mã legacy commit đúng bảng mã:** đang gõ màn hình hiện dạng đã encode
  ("®­îc") nhưng dấu cách cuối từ lại đổ nguyên văn Unicode ra màn hình. Giờ cả từ kết thúc, gõ tắt
  và emoji shortcode đều đi qua bộ encode như mọi đường commit khác.
- **Tải model gợi ý từ an toàn hơn:** tệp tải về được đối chiếu mã kiểm tra trước khi ghi, và model
  cũ không bị thay thế nếu tải về hỏng; phần tải bị treo cũng tự dừng thay vì đứng mãi.
- **Cập nhật qua trình cài của hệ thống không còn báo xong trước:** khi mở gói bằng trình cài hệ
  thống, MăngRS giữ gói lại cho tới khi trình cài đọc xong và nói rõ là mới chỉ mở gói; bấm Huỷ lúc
  đang tải bản mới cũng dừng tải ngay thay vì chờ tải xong.
- **Lưu cài đặt không còn hoàn lại thay đổi từ phím tắt:** đổi một cài đặt trong cửa sổ ngay sau khi
  phím tắt đổi cài đặt khác nay giữ cả hai thay đổi thay vì mất thay đổi kia.
