# Changelog

**Tiếng Việt** | [English](docs/CHANGELOG-en.md)

Những thay đổi người dùng cảm nhận được khi gõ và trong cửa sổ cài đặt, mới nhất ở trên. Tệp này là
nguồn cho tab **Bản mới** của trang mangrs.site và cho thân bài phát hành trên GitHub; bản tiếng Anh
đầy đủ hơn dành cho người đọc code nằm ở docs/internal/CHANGELOG.md trong repo private.

Mỗi bản một mục, phân loại **Thêm**, **Thay đổi**, **Sửa lỗi**. Bản đã phát hành không sửa lại.

## [Unreleased]

### Thay đổi

- **Câu chữ bốn hộp thoại cập nhật:** không có bản mới thì báo **Không có cập nhật** kèm "Phiên bản
  hiện tại đang là phiên bản mới nhất vX.Y.Z"; hộp mời mang tiêu đề **Phiên bản mới X.Y.Z** và nói
  rõ bấm Cập nhật ngay để cài; cài xong thì tiêu đề là **Cập nhật thành công** kèm "Hoàn tất cập nhật
  phiên bản X.Y.Z, khởi động lại ibus để tiếp tục sử dụng"; hộp lỗi chỉ còn một câu "Không thể cập
  nhật do lỗi bất định, vui lòng thử cài đặt từ mã nguồn MăngRS" thay cho thông báo kỹ thuật riêng
  của từng trường hợp.

### Sửa lỗi

- **Thu hẹp rồi mở rộng cửa sổ không còn đưa về trang Chung:** đang đứng ở trang Giới thiệu mà
  kéo cửa sổ hẹp lại dưới 900 px rồi mở rộng ra thì danh sách trang tự chọn dòng đầu, kéo cửa sổ
  về trang Chung và bỏ chọn dòng Giới thiệu. Giờ trang đang mở được giữ nguyên và danh sách chỉ
  còn một dòng được chọn.
- **Bấm Cập nhật ngay lần hai không tải lại gói:** mỗi lượt bấm đều tải lại toàn bộ gói cài dù lần
  trước đã tải xong, vì mỗi lượt dùng một thư mục tạm mới rồi xoá sau khi cài. Giờ gói nằm trong
  một thư mục riêng là /tmp/mangrs-updater, tệp đã có mà đúng mã kiểm tra thì dùng lại, không tải
  nữa. Cài xong thì thư mục bị xoá, nên khởi động lại máy là mất và lượt sau tải lại như thường.
- **Hộp thoại cập nhật nói đúng việc đang làm:** hộp mời bản mới bảo mở trang phát hành bằng trình
  duyệt trong khi bấm Cập nhật ngay là tải và cài luôn; hộp sau khi cài bảo khởi động lại IBus
  trong khi nút của chính nó là Khởi động lại MăngRS; nút bỏ qua của hộp mời ghi Hủy thay vì Để
  sau; và cửa sổ tiếng Anh hiện chữ Việt vì thiếu ba câu. Giờ mỗi hộp thoại nói đúng bước đang
  diễn ra.

## [v1.3.8] - 12/12/2026

Backspace ở chế độ Flow xoá đúng một ký tự mỗi lần bấm, bốn chế độ hiện từ trả về phím gốc giống
nhau và gõ tiếng Anh không còn lặp ký tự. Hộp thoại cập nhật hiện tiến độ tải và không còn dừng
chết trên máy thiếu trình cài gói.

Core: bamboo-core 0.7.0

### Thay đổi

- **Hộp thoại tải bản mới có thanh tiến trình:** phần trăm đọc từ meter của curl hoặc wget khi
  đang tải, thay cho một dòng chữ tĩnh.
- **Mở cửa sổ cài đặt không chờ lệnh kiểm tra hệ thống:** các thông tin về máy và engine
  được đọc ở luồng nền sau khi cửa sổ hiện, và mỗi lệnh kiểm tra có hạn chờ riêng.

### Sửa lỗi

- **Backspace ở chế độ Flow xoá ngay từ lần bấm đầu:** từ bản hiện phím gốc ở
  ba chế độ gõ trực tiếp, Backspace trong Flow đi qua lệnh chèn phím xoá mà
  ứng dụng nhận qua bộ gõ không thực thi, nên phải bấm vài lần mới mất một
  chữ ("user" rồi bấm năm lần chỉ mất một ký tự). Giờ Flow chuyển thẳng phím
  cho ứng dụng như trước, mỗi lần bấm xoá đúng một ký tự.
- **Từ trả về phím gốc hiện đúng như đã gõ ở mọi chế độ:** trước đây chỉ Preedit
  hiện đúng, còn Surrounding, Flow và Forward Backspace hiện chữ đã ghép dấu
  ("tues" ra "túe", "user" ra "ủe") cho tới khi bấm dấu cách. Giờ bốn chế độ
  giống nhau. Backspace trong những từ đó xoá đúng ký tự đang thấy ("ues" +
  Backspace ra "ue"), với cả hai lựa chọn ở mục xoá dấu.
- **Từ đã trả về phím gốc không còn mất ký tự khi gõ tiếp:** phím dấu gõ sau
  đó bị áp lên chữ đã trả về nên từ ngắn đi ("tirer" ra "tier" ở Preedit và
  Flow), riêng Flow còn lặp ký tự giữa từ cho tới khi dấu cách viết lại cả từ.
  Giờ cả bốn chế độ giữ đúng các phím đã gõ.
- **Không còn lặp ký tự khi gõ tiếng Anh ở chế độ Surrounding và Forward
  Backspace:** gõ một từ tiếng Anh mà bộ gõ phải trả về phím gốc giữa từ rồi
  gõ tiếp thì chữ ra lặp một ký tự ("tired" thành "tiired", "pixel" thành
  "piixel"). Giờ từ ra đúng như đã gõ.
- **Cập nhật ngay chạy được trên máy không có ứng dụng mở gói cài:** trên máy không đăng ký trình
  cài cho gói .deb hoặc .rpm, bản trước dừng ở lỗi "No application is registered as handling this
  file" sau khi tải xong. Giờ MăngRS thử mở trình cài của hệ thống trước, và khi máy không có,
  tự cài gói qua pkexec bằng apt-get, dnf, zypper hoặc yum với lời nhắc mật khẩu như thường lệ.
- **Không còn mất ký tự đầu từ với ứng dụng bỏ qua lệnh xoá:** gõ xong xoá một chữ trong
  ứng dụng không thực hiện lệnh xoá của giao thức, phần chữ còn lại hiện đúng như ở ứng
  dụng thường thay vì mất ký tự đầu.
- **Tệp model hỏng không còn làm treo bộ gõ:** tệp gợi ý từ bị lỗi khi tải được nhận diện
  và bỏ qua ngay, bộ gõ gõ tiếp bình thường thay vì đứng hình tới khi khởi động lại.
- **Báo cáo lỗi che đủ chữ đã gõ:** nút sao chép báo cáo nay che cả những dòng nhật ký ghi
  chữ thật dưới các tên trường khác, không chỉ hai trường cũ.
- **Không còn mất từ khi tạm dừng gõ rồi gõ tiếp:** dừng gõ giữa từ đủ lâu khiến từ được commit
  âm thầm và chữ gõ tiếp viết đè lên ("viet", nghỉ, "n" cho ra "n" thay vì "vietn"). Giờ từ
  được giữ lại nguyên vẹn như đã gõ.
- **Sửa dấu trên từ viết hoa hoạt động lại:** từ gõ bằng Caps Lock trước đây bỏ qua mọi phím sửa
  dấu một cách âm thầm, kể cả phím bỏ dấu ("CHÀO" + "z" vẫn giữ nguyên dấu), vì engine so phím
  chữ thường với chữ hoa ứng dụng báo về. Giờ "CHÀO" + "s" ra "CHÁO" và "CHÀO" + "z" ra "CHAO".
- **Bộ gõ VNI và VIQR sửa dấu từ đã commit mà không làm sập phiên:** phím dấu của hai bộ gõ này
  là chữ số và dấu câu, phép xoá đi tính thiếu một ký tự và gửi lệnh xoá vượt phạm vi, mutter bỏ
  cuộc và kéo cả phiên GNOME theo. Giờ "hỏi" + "1" ra "hói" thay vì "1hói" hoặc mất phiên.
- **Chọn ứng viên trên dải gợi ý với bảng mã VIQR:** độ dài từ đã encode khác từ Unicode ("víe"
  thành "vi'e"), phép kiểm hoá chống chữ cũ từ chối mọi từ có dấu và phím số rơi thẳng vào văn
  bản. Giờ chọn ứng viên commit đúng từ.
- **Không còn "chaoào" ở ứng dụng chậm áp dụng phím xoá:** chữ chèn của đường từng phím từng
  vượt lên trước các phím xoá của chính nó (tìm kiếm GNOME Shell, trình đầu X11); giờ phép chèn
  chờ bằng chứng các phím xoá đã vào màn hình, và khi phím xoá bị nuốt thì từ giữ nguyên dạng
  đã gõ thay vì hỏng chữ.
- **Chọn ứng viên trên dải gợi ý giữ đúng chữ hoa/thường đã gõ:** ứng viên lấy từ bảng từ vựng
  dạng chữ thường, nên pick trên từ đang soạn "CHÀO" hoặc "Chào" commit "chào" mất sạch kiểu
  chữ. Giờ pick mang theo quy luật chữ của từ đang soạn.
- **Emoji không còn nhảy xen vào giữa từ ở chế độ Flow:** bấm menu emoji ngay sau khi gõ,
  khi lô chữ cuối chưa kịp vào app, biểu tượng cảm xúc bị chèn trước phần chữ còn treo
  ("😀cha"). Giờ lô chữ land trước rồi emoji đứng sau ("cha😀").
- **Chế độ Flow với bảng mã legacy commit đúng bảng mã:** đang gõ màn hình hiện dạng đã encode
  ("®­îc") nhưng dấu cách cuối từ lại đổ nguyên văn Unicode ra màn hình. Giờ cả từ kết thúc, gõ
  tắt và emoji shortcode đều đi qua bộ encode như mọi đường commit khác.
- **Tải model gợi ý từ an toàn hơn:** tệp tải về được đối chiếu mã kiểm tra trước khi ghi,
  và model cũ không bị thay thế nếu tải về hỏng; phần tải bị treo cũng tự dừng thay vì
  đứng mãi.
- **Cập nhật qua trình cài của hệ thống không còn báo xong trước:** khi mở gói bằng trình
  cài hệ thống, MăngRS giữ gói lại cho tới khi trình cài đọc xong và nói rõ là mới chỉ mở
  gói; bấm Huỷ lúc đang tải bản mới cũng dừng tải ngay thay vì chờ tải xong.
- **Lưu cài đặt không còn hoàn lại thay đổi từ phím tắt:** đổi một cài đặt trong cửa sổ
  ngay sau khi phím tắt đổi cài đặt khác nay giữ cả hai thay đổi thay vì mất thay đổi kia.

## [v1.3.7] - 09/12/2026

Cửa sổ cài đặt tự kiểm bản mới mỗi giờ, tải gói vào thư mục tạm rồi xoá ngay sau khi cài, cài xong
thì có nút **Khởi động lại MăngRS** để panel và bộ gõ dùng bản mới luôn, và nhật ký gỡ lỗi chỉ còn
một tệp.

## [v1.3.6] - 09/12/2026

Hai cửa sổ từng lệch nhau giờ dùng chung một danh sách: hộp thoại thêm mục của menu panel và hộp
thoại thêm phím tắt có cùng ô tìm kiếm, chia nhóm và dấu tích ở mục đang chọn; tùy chỉnh riêng của
từng app hiện đủ hàng như cửa sổ chính. Gõ trong ô địa chỉ Chrome không còn lặp chữ, Backspace kiểu
_Xóa từng ký tự_ xoá đúng một ký tự, và cài đặt không còn phải tải model bằng tay.

### Thêm

- **Hai hộp thoại cùng một danh sách:** thêm mục cho menu panel và thêm phím tắt riêng dùng chung ô
  tìm kiếm, các mục chia nhóm và dấu tích ở mục đang chọn.
- **Tùy chỉnh từng app đủ hàng:** có cả ba lựa chọn của _Sửa lỗi gõ trong ô địa chỉ_, hàng _W thành
  ư_, hàng _Ngôn ngữ gợi ý_; nhóm _Nhịp gõ_ mỗi mốc chỉ còn một hàng có ô số và công tắc riêng của
  app.

### Thay đổi

- **Model và bộ cài:** install.sh không tải model nữa, model tải trong cửa sổ cài đặt nên bộ cài hệ
  thống không ghi gì vào thư mục người dùng.

### Sửa lỗi

- **Ô địa chỉ Chrome hết lặp chữ:** bản Chrome mới coi gợi ý của nó là vùng bôi đen nên lệnh xoá ăn
  vào đó, sinh ra dđóc thay vì đóc. Cả _Xoá thẳng_ lẫn _Chèn dấu ·_ giờ ra đúng chữ và không đụng
  tới vùng bôi đen của người dùng.
- **Xóa từng ký tự đúng nghĩa:** Backspace xoá đúng một ký tự trên màn hình, không hoàn dấu, không
  trả phím; gõ push rồi Backspace ra pus (trước là pú).

## [v1.3.5] - 08/12/2026

Model gợi ý từ chuyển từ thứ phải cài tay sang thứ cửa sổ tự tải: bật _Gợi ý từ khi gõ_ mà chưa có
model thì cửa sổ hỏi và tải giúp, trang **Gỡ lỗi** có nút tải riêng. Model nằm trong thư mục người
dùng nên không cần root, và cửa sổ có thêm nút kiểm tra cập nhật.

### Thêm

- **Model ngay trong cửa sổ:** bật _Gợi ý từ khi gõ_ là cửa sổ hỏi và tải model (~100 MB) giúp, có
  thanh tiến trình và nút huỷ; hàng _Model gợi ý từ_ ở trang **Gỡ lỗi** có nút tải riêng.
- **Không cần root cho model:** model chuyển sang ~/.config/ibus-mangrs/model/, tên tệp có số phiên
  bản; bộ gõ không đọc /usr/share nữa và tự chọn bản cao nhất khi có nhiều bản.
- **Kiểm tra cập nhật:** biểu tượng tròn ở hàng **Giới thiệu** hiện khi có bản mới, và tab **Chung**
  có nút _Kiểm tra ngay_. Bấm là tải đúng gói của máy, kiểm SHA-256 rồi cài (Arch: qua install.sh).

### Thay đổi

- **Cài nhanh hơn:** install-online.sh lấy gói đã biên dịch trước, chỉ build khi distro không có gói
  hoặc khi thêm --source.

### Sửa lỗi

- Hộp thoại tải model không còn treo ở 1/96; huỷ tải thì công tắc gợi ý tắt lại; hai cột trang
  **Thông tin hệ thống** thẳng mép trên; nhóm _Cách chèn_ gộp thành một hàng _Backend_.

## [v1.3.4] - 07/12/2026

Trang **Gỡ lỗi** được dựng lại theo chuẩn GNOME và cửa sổ cài đặt thu hẹp được, trong khi các bản
phát hành có thêm gói .deb và .rpm cài sẵn. Trang này cũng chỉ đúng tiến trình engine đang gõ thay vì
đọc nhầm bản chạy dở.

### Thêm

- **Kiểm tra nhanh** trong tab thông tin: năm hàng chấm màu cho biết engine có chạy (kèm PID),
  extension có trả lời, phiên là wayland hay X11, cách chèn đã chọn có dựng được không, và có bản mới
  hơn bản đang chạy không. Báo cáo sao chép mở đầu bằng chính các kết quả đó dạng [OK] / [CẦN CHÚ Ý].
- **Hàng extension một nút:** _Cài đặt_ / _Cập nhật_ / _Bật_ / _Đăng xuất_, và không nút nào khi
  extension đang chạy; hai nút _Tắt_ và _Gỡ_ bị bỏ vì tắt extension là luật theo app ngừng nhận tên
  app.
- **Gói cài sẵn:** mỗi bản có thêm .deb (Ubuntu 24.04 trở lên) và .rpm (Fedora 41 trở lên) bên cạnh
  tệp tar.gz, cùng một binary và cùng đăng ký với IBus.

### Thay đổi

- **Cửa sổ cài đặt thu hẹp được:** trước đây cửa sổ đứng ở 885px nên kéo nhỏ là các hàng bị cắt
  ngang; nay hạ xuống còn khoảng 440px, hàng trong trang co theo cửa sổ thay vì trượt ra ngoài mép.
- **Trang Gỡ lỗi dựng lại:** một cột giữa cửa sổ chia hai tab _Nhật ký trực tiếp_ và _Thông tin hệ
  thống_; khung log cao cố định và luôn bám dòng mới nhất; thanh log gộp thành một hàng; nút _Khởi
  động lại IBus_ thành một icon trên thẻ trạng thái; nút ẩn nội dung gõ thành icon con mắt cạnh _Sao
  chép báo cáo_.
- **Thông tin hệ thống gọn hơn:** hai cột bằng nhau tự gập về một cột khi cửa sổ hẹp hơn 720sp, giá
  trị hiện monospace căn phải, hàng _Tệp_ mở được thư mục chứa.
- **Tab Giới thiệu:** phiên bản nằm dưới logo, _Tác giả_ và _Trang chủ_ chuyển vào hộp _Giới thiệu
  chi tiết_, _Giấy phép_ và _Báo cáo lỗi_ thành liên kết, _Ghi công_ liệt kê bốn dự án cùng tác giả.

### Sửa lỗi

- Trang **Gỡ lỗi** chỉ đúng engine đang gõ (trước đây có lúc lấy nhầm tiến trình cũ nên PID sai và
  báo "Có bản mới" dù vừa cài xong) và tự đọc lại thông tin mỗi vài giây thay vì chỉ khi có dòng log
  mới.
- Hai hàng tiêu đề nhóm trong cửa sổ tùy chỉnh của app không còn trống trên Ubuntu 24.04 và Fedora
  41, nơi chữ **Dấu & Chính tả** bị hiểu là markup.

## [v1.3.3] - 07/12/2026

_Xóa dấu bằng Backspace_ gộp thành một hàng sáu lựa chọn thay cho hai dropdown, cửa sổ tùy chỉnh
riêng của từng app mang đủ mọi mục app được phép đổi, và model gợi ý từ tách sang repo riêng nên mã
nguồn tải về nhẹ đi rất nhiều.

### Thay đổi

- **Xóa dấu bằng Backspace** gộp thành **một** hàng sáu lựa chọn (_Gỡ dấu trước_, _Lùi từng phím_,
  _Xóa từng ký tự_, _Xóa & nhả phím_, _Xóa & hoàn dấu_, _Xóa đầy đủ_), mỗi lựa chọn có ví dụ ngay
  dưới hàng. Cài đặt đã lưu giữ nguyên hành vi.
- **Tùy chỉnh riêng cho từng app** có đủ mọi mục app được phép đổi: kiểu dấu mới, dấu tự do, trả phím
  gốc, ẩn gạch chân, gạch chân cho app XIM, sửa ô địa chỉ, xoá phím lặp, và nhóm _Gõ tắt_. Mục nào
  khác cài đặt chung thì hiện chữ **Modify**, và hàng chưa đặt riêng hiện đúng giá trị đang dùng.
- **Cài đặt gọn hơn:** model gợi ý từ tách sang repo riêng nên mã nguồn tải về chỉ còn khoảng 1,6 MB
  thay vì gần 96 MB; install.sh tự tải model, gói Arch lấy model như source thứ hai. Bỏ ô lọc trong
  bảng _Nhịp gõ_.

### Sửa lỗi

- **Gõ tiếng Anh:** từ hiện đúng phím ngay khi vừa gõ xong (life không còn thành lìe), bấm phím dấu
  qua lại không để lại chuỗi vô nghĩa, và gõ tiếp sau khi xoá cả từ bằng Backspace không còn dính
  dấu (left không còn thành lèt).
- **Flow, Surrounding, Forward Backspace:** URL gõ một hơi bị đảo chữ, từ mất phần vừa gõ lại, rơi
  chữ cái đầu sau một lần bị nuốt phím xoá, và từ đang gõ biến mất khi hai phím xuống quá nhanh.

## [v1.3.2] - 05/12/2026

Các công tắc thử nghiệm quanh việc giữ phím gộp thành một luật: giữ phím thì ra chữ thô thay vì ghép
dấu, và phím dấu bấm ngay sau lúc giữ thuộc về dấu. _Sửa dấu từ đã gõ_ hoạt động sau Backspace, giữ
con trỏ đúng chỗ và chỉ bỏ dấu khi phím yêu cầu; Backspace sau phím dấu lấy lại phím đó; gõ không
còn xuống cấp thành chữ thô cho tới lần ibus restart.

### Thêm

- **Giữ phím** (công tắc thử nghiệm _Giữ phím lặp như bàn phím thường_): phím giữ stream chữ thô thay
  vì ghép dấu (o, o ra ô, phím o thứ ba bắt đầu giữ thành ooo), nhấn space không còn viết lại chữ
  đang giữ, mỗi Backspace xoá đúng một chữ; giữ phím phân biệt với bấm hai lần bằng lúc nhả phím.
- **Bảng Emoji và Gõ tắt** thành bảng hai cột (KHOÁ / NỘI DUNG) sửa được tại chỗ: bấm vào dòng là hai
  ô hiện ra đúng trên chữ cũ, Enter lưu, Esc trả lại; nút _Thêm_ có chữ thay cho dấu + trơ.

### Thay đổi

- **Sửa dấu từ đã gõ:** gộp thành một hàng chọn 5 mức (_Tắt_, _Cuối từ, giữ chỗ_, _Trong từ, giữ
  chỗ_, _Cuối từ, về cuối_, _Trong từ, về cuối_); bấm lại đúng phím dấu không mất dấu nữa; hoạt động
  cả sau Backspace.
- **Bỏ hai công tắc chưa bao giờ có tác dụng:** _Giữ từ khi gõ thêm phím_ (chỉ đổi chữ lúc đang gõ mà
  lại làm hỏng từ tiếng Anh: version ra véion, sort ra sỏt) và _Từ điển của tôi_ (dùng _Gõ tắt_ thay
  thế).
- **Cài đặt:** tệp cài đặt bỏ tiền tố ibus- (component là mangrs.xml, icon mangrs.png) nên engine
  không bị đăng ký hai lần sau khi nâng cấp; model gợi ý từ cài một lần cho cả máy ở
  /usr/share/ibus-mangrs/model/ và uninstall.sh dọn luôn.

### Sửa lỗi

- **Backspace sau phím dấu** lấy lại phím đó thay vì xoá chữ bạn cần: u e s (úe) rồi Backspace ra ue,
  không còn ú.
- **Flow:** hết lặp chữ khi app hiện chậm (Xinn chào cácác bạn, tôii, yêuu), hết mất chữ khi đổi dấu
  (hieenj ra hện hay hiêên), cùng một từ ra cùng kết quả dù gõ nhanh hay chậm (cauj không còn lúc cạu
  lúc cậu), và đổi dấu không nháy trong Chrome không còn ăn chữ rồi lặp.
- **Gõ không còn xuống cấp tới lúc ibus restart:** sau khi đổi cài đặt, từng có lúc mọi từ ra chữ thô
  (tungf, chaof); engine chỉ kết luận app nuốt lệnh xoá khi thấy cùng một báo cáo hai lần liền.

## [v1.3.1] - 02/12/2026

_Sửa dấu từ đã gõ_ vào thẳng trang **Thử nghiệm**: đặt con trỏ trong hoặc sau một từ đã có trên màn
hình rồi bấm phím dấu để sửa dấu tại chỗ, bấm lại để bỏ dấu, và có lựa chọn đưa con trỏ về cuối dòng
sau đó. Hai công tắc khôi phục gộp thành một, và mỗi app giữ được bản sao riêng của cả bảng _Tùy
chỉnh gõ_.

### Thêm

- **Sửa dấu từ đã gõ** (hàng thử nghiệm): sửa dấu của từ đã gõ ngay tại chỗ, không phải xoá rồi gõ
  lại.
- **Mỗi app một bảng Tùy chỉnh gõ:** luật của app mang được bản sao riêng của cả bảng.

### Thay đổi

- **Hai công tắc khôi phục gộp thành một:** _Khôi phục từ không phải tiếng Việt_.
- **Một trình sửa chung:** _Gõ tắt_, _Bảng emoji riêng_ và _Từ điển của tôi_ dùng chung một trình sửa.
- **Xóa dấu bằng Backspace** có thêm lựa chọn thứ tư, _Xóa cả chữ, hoàn dấu_.

### Sửa lỗi

- **Flow:** Backspace hoàn lại dấu vừa bỏ và gõ lại từ giống các chế độ khác.
- **Ô địa chỉ trình duyệt:** phần sửa lỗi gõ trong ô địa chỉ bật sẵn.
