<!-- version: 1.5.0 -->

Bản này thêm phím tắt mở tùy chỉnh theo ứng dụng, làm gọn Sửa dấu từ đã gõ và sửa nhiều lỗi
Backspace, Flow, bảng mã cũ, emoji cùng gõ tắt.

## Thêm

- **Phím tắt mở tùy chỉnh riêng cho ứng dụng:** thêm phím tắt mặc định để trống, gán tổ hợp để mở
  bảng tùy chỉnh của ứng dụng đang dùng.

## Thay đổi

- **Sửa dấu từ đã gõ còn bốn lựa chọn, thêm Giữ vị trí:** Tắt, Về cuối từ, Về cuối dòng, Giữ vị trí;
  sửa được khi con trỏ trong hoặc cuối từ.
- **Hai phím tắt theo ứng dụng báo trạng thái extension MăngRS Focus** khi extension chưa cài, đang
  tắt, cũ hoặc cần đăng xuất.
- **Từ dài không còn bị tách ở mốc 32 phím:** từ dài vẫn ở một composition; Backspace và undo đi
  xuyên qua mốc cũ.
- **Backspace mở lại từ trước để sửa tiếp ở mọi chế độ:** `tin0`, Backspace, `s` ra `tín`; `chao`,
  dấu cách, Backspace, `s` ra `cháo`.
- **Gõ hai lần cùng phím ngoặc ra ký tự ngoặc:** `[` ra `ơ`, bấm `[` lần nữa ra `[`; tương tự `]`,
  `{`, `}`.
- **Gõ tắt hiện ngay ở phím cuối của khoá:** `tks` ra `thanks`, Backspace ra `tk`; khoá ngắn chờ khi
  có khoá dài hơn.

## Sửa lỗi

- **Bảng mã cũ:** Gạch chân mã hoá đúng ngay khi gõ, kể cả từ dài và sau Backspace; Backspace và gõ
  tắt khớp độ rộng ký tự.
- **Emoji:** mã khớp và không khớp xử lý đúng, chữ sau mã đã đóng không bị hiểu nhầm thành mã mới.
- **Hai dấu cách thành dấu chấm:** chạy đúng sau chữ VIQR và không mất dấu chấm khi từ sau khôi
  phục.
- **Backspace và khôi phục từ:** sửa các ca mất chữ, nhân chữ, sai dấu hoặc không ghép tiếp được sau
  Backspace ở cả bốn chế độ.
- **Flow:** giữ đúng chữ khi gõ nhanh, Backspace qua từ, sau gạch ngang dài, mũi tên, emoji và phím
  lặp; không còn lặp hoặc mất từ.
- **Tùy chỉnh theo ứng dụng và cài đặt:** sửa dấu, xoá dấu theo app có hiệu lực ngay; đổi lựa chọn
  áp dụng ngay; bảng Gõ tắt không treo.
- **X11/XIM:** sửa dấu, thứ tự xoá và dấu kết thúc đúng khi ứng dụng không báo vùng chữ.
- **Google Docs:** Backspace sau gõ tắt và hoàn dấu chạy lại ở Surrounding; giữ Backspace xoá nhanh
  đúng nhịp.
