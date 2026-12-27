# Kiến trúc MăngRS

**Tiếng Việt** | [English](ARCHITECTURE-en.md)

Trang này tả cách bộ gõ được ghép lại, để người đọc hoặc sửa code biết nên mở tệp nào và code phải
giữ những quy tắc nào. Hành vi người dùng thấy nằm ở [FEATURES-vi.md](FEATURES-vi.md), ranh giới
tin cậy ở [SECURITY.md](../SECURITY.md), cách gửi thay đổi ở
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Cách hoạt động trong một cái nhìn

```
+----------------------------------------------------------------------------------+
| ứng dụng: trình soạn, trình duyệt, terminal, client XIM                          |
| gửi phím và FocusInId / báo cáo SetSurroundingText; nhận signal chữ và phím      |
+---------------------+----------+------------------------------------+------------+
                      |  sự kiện phím                                 ^ chữ/phím
                      v                                               |
                 +--------------------+
                 | ibus-daemon        |
                 | bus riêng          |
                 +----+----------+----+
                      |          ^                                    |
      ProcessKeyEvent |          | signal IBus phát ra                |
                      v          |                                    |
+---------------------+----------+------------------------------------+------------+
| ibus-engine-mangrs                                                  |            |
| +-- src/server/ --------------------------------------------------+ |            |
| | lọc thông điệp: ProcessKeyEvent, FocusInId, SetSurroundingText  | |            |
| |   -> cổng nạp cấu hình (phím / vòng chờ rảnh / FocusIn)         | |            |
| |   -> phím tắt, menu panel, bảng chọn app và emoji               | |            |
| |   -> focus và tên app (tiện ích Shell, rồi xprop)               | |            |
| |   -> bộ máy cụm: watchdog echo, đệm phím gõ,                    | |            |
| |      phát lại, hoãn theo focus, kho tạm, nơi giữ chèn           | |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | src/engine/ (không biết D-Bus): chọn chế độ, khóa theo từ,      | |            |
| |   đường phím, đối chiếu và sửa chữ quanh con trỏ,               | |            |
| |   Backspace, retone, chờ thích ứng, xếp hạng, luật              | |            |
| |   macro và cuối từ                                              | |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | bamboo_wrapper.rs --> bamboo-core --> Outcome (Edit/Finish/Pass)| |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | Action -------------------------------------------------------->| |            |
| +-- phát Action --------------------------------------------------+ |            |
+-------+-------------+---------------------+-------------------+------------------+
        |             |                     |                   |
        v             v                     v                   v
  CommitText /  Delete-            Backspace chèn        ForwardKeyEvent /
  UpdatePreedit SurroundingText    (uinput, XTest,       ForwardBackspaces
  / HidePreedit                    wlr-vk, libei)        qua IBus
        |             |                     v                   |
        |             |          +----------+----------+        |
        |             |          | compositor hoặc     |        |
        |             |          | thiết bị hạt nhân   |        |
        |             |          +----------+----------+        |
        |             |                     |                   |
        |             |                     v                   |
        |             |         phím Backspace/Delete           |
        |             |                     |                   |
        +-------------+---------------------+-------------------+
                      signal và phím tới ứng dụng
```

Năm chế độ hiển thị quyết định dòng Action có nghĩa gì với một từ:

| Chế độ | Dòng Action |
|---|---|
| preedit | UpdatePreeditText khi đang gõ, CommitText ở cuối từ |
| surrounding | CommitText mỗi phím, viết lại phần đuôi từ bằng DeleteSurroundingText |
| flow | các phím gom thành một lần chốt sau một khoảng ngắn; phím đổi dấu viết lại phần đuôi bằng Backspace chèn, hoặc một lần xoá theo giao thức kèm chốt khi bật Đổi dấu không nhấp nháy |
| forwardbackspace | CommitText mỗi phím, phần xoá là ForwardBackspaces qua IBus |
| off | không xử lý tiếng Việt; macro vẫn chạy |

Báo cáo chữ quanh con trỏ của ứng dụng đi từ client qua ibus-daemon vào src/server/ rồi tới bước
đối chiếu của tầng xử lý. Tên ứng dụng đang focus lấy từ tiện ích Shell trước và xprop sau, rồi
dùng cho App Rules. Cửa sổ cài đặt và bộ gõ chỉ dùng chung config.toml, nên mọi thay đổi trong cửa
sổ đều qua cổng nạp lại cấu hình.

## Một bộ gõ IBus là gì

ibus-daemon chạy ibus-engine-mangrs như một tiến trình con của người dùng. Tiến trình đó nhận tên
trên bus là org.freedesktop.IBus.mangrs và đăng ký bộ gõ tên ibus-mangrs, khớp với
data/system/mangrs.xml. Ba tên này phải giống nhau, nếu không daemon sẽ không khởi chạy bộ gõ và
cũng không báo lỗi. Tên crate ibus_mangrs không xuất hiện trên bus.

Cửa sổ cài đặt nằm trong cùng tệp thực thi: chạy ibus-engine-mangrs -gui thì mở cửa sổ GTK4 thay vì
chạy bộ gõ. Các công tắc tương thích và phần còn lại của cài đặt dùng chung config.toml, nên cửa sổ
cài đặt không có đường riêng tới bộ gõ.

## Ba tầng và luồng một phím

```
server/            D-Bus và giao thức IBus
  └─ engine/       máy trạng thái, không có kiểu dữ liệu D-Bus, phát ra Action
       └─ bamboo_wrapper.rs    điểm chạm duy nhất tới bamboo-core, trả về Outcome
```

Tầng server là chỗ duy nhất biết IBus: nhận sự kiện phím, đọc và ghi preedit, gửi
DeleteSurroundingText, chèn phím, đọc tên ứng dụng đang focus, và làm mới cấu hình khi tệp đổi.

Tầng xử lý quyết định một phím gõ thành chữ gì. Nó không gọi D-Bus, không mở tệp của người dùng,
không chèn phím, chỉ trả về Action. Nhờ vậy toàn bộ logic gõ test được mà không cần daemon, và các
bảng golden chạy qua đúng đường đó.

bamboo_wrapper.rs là module duy nhất chạm bamboo-core. Nó tự tính phần chênh lệch bằng cách so với
đầu ra lần trước của chính nó, không tin phần chênh lệch mà bamboo trả về.

```
sự kiện D-Bus
  → lọc phím, kiểm tra cấu hình có đổi không
  → phím tắt xoay vòng, khớp thì dừng ở đây
  → Engine::process_char
       → key_mode(): chọn chế độ hiệu lực rồi giữ cố định chế độ đó cho cả từ
       → verify_surrounding(): đối chiếu chữ ứng dụng gửi lên với phần đuôi từ mình tin
       → bamboo_wrapper, rồi Outcome (Edit, Finish, PassThrough)
  → Action
  → server gửi signal: CommitText, UpdatePreeditText, HidePreedit,
    DeleteSurroundingText, InjectBackspaces, RewriteByBackspace, CommitNow, ForwardBackspaces
```

Chế độ hiệu lực được chọn một lần cho mỗi từ rồi giữ tới hết từ, nên năng lực hay focus đổi giữa
chừng không làm từ đang gõ đổi cách xử lý. Bảng tra luật đứng sau chế độ được cache theo cặp
(app_name, client) và xóa mỗi lần áp cấu hình.

Tầng xử lý trả về Action. Tầng server đổi chúng thành CommitText, UpdatePreeditText, HidePreedit,
DeleteSurroundingText, các action chèn Backspace (InjectBackspaces và RewriteByBackspace, nhấn qua
backend đang giữ, kèm CommitNow cho commit giữ lại của từng phím), ForwardBackspaces (sự kiện
Backspace chuyển tiếp qua IBus), và các signal về menu và bảng chọn.

## Năm chế độ, năm hợp đồng

| Chế độ | Hợp đồng | Cần gì | Thiếu thì sao |
|---|---|---|---|
| Gạch chân (preedit, mặc định) | chữ hiện ngay tại con trỏ có gạch chân, hết từ thì vào văn bản | client nhận preedit | rơi về Surrounding |
| Surrounding (surrounding) | mỗi phím vào ngay, phần đuôi từ viết lại bằng DeleteSurroundingText, đối chiếu với báo cáo của ứng dụng | một đường xoá chạy được | bộ gõ tự chọn: báo cáo chữ quanh con trỏ, chèn phím, hoặc Backspace chuyển tiếp |
| Flow (flow) | các phím gõ nhanh gom thành một lần chốt sau một khoảng ngắn; phím đổi dấu viết lại phần đuôi bằng Backspace chèn, hoặc một lần xoá theo giao thức kèm chốt khi bật Đổi dấu không nhấp nháy; hết từ thì chốt | một đường chèn phím | rơi về Forward Backspace |
| Forward Backspace (forwardbackspace) | mỗi phím vào ngay, phần xoá là sự kiện Backspace chuyển tiếp qua IBus | chỉ IBus | không rơi về đâu |
| OFF (off) | tắt xử lý tiếng Việt; macro vẫn chạy | không cần gì | không có |

Các giá trị chế độ đã bỏ vẫn nạp và tự chuyển khi phân tích cấu hình: nonpreedit thành surrounding,
turbo, select và smoothforward thành flow, forwardselect và cách viết forwardkeyevent cũ thành
forwardbackspace, defaulttyping thành off, auto thành preedit. Tệp cũ vẫn nạp được và không bị ghi
đè sau lưng người dùng.

### Bảng hỗ trợ

Chỉ GNOME Wayland đã được chạy thử. Các cột còn lại là thiết kế, không phải kết quả kiểm chứng. Ô ghi một
backend nghĩa là backend đó phục vụ chế độ khi đường ưu tiên không dựng được, và quyết định được ghi
vào nhật ký.

| Chế độ | GNOME Wayland | Hyprland | wlroots khác | X11 (XFCE và loại khác) | Client XWayland |
|---|---|---|---|---|---|
| Preedit | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế |
| Surrounding | theo thiết kế, cần ứng dụng gửi báo cáo | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế |
| Flow | uinput | WlrVirtualKeyboard, dự phòng uinput | WlrVirtualKeyboard, dự phòng uinput | XTest, dự phòng uinput | backend của phiên |
| Forward Backspace | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế |
| OFF | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế | theo thiết kế |

Theo thiết kế nghĩa là hợp đồng của chế độ chạy không đổi. Ứng dụng không bao giờ gửi báo cáo chữ
quanh con trỏ vẫn được hưởng hợp đồng của Surrounding qua đường xoá chèn phím hoặc chuyển tiếp. Một
compositor chỉ mở portal sẽ tới libei qua xdg-desktop-portal RemoteDesktop thay vì dịch vụ của
mutter: cùng socket EIS, hỏi quyền lần đầu, và không có cột kiểm chứng riêng.

### Cách chọn chế độ hiệu lực

Engine::effective_mode lấy chế độ được yêu cầu từ luật theo app của client trước, rồi mới tới chế
độ chung. OFF dừng ngay: không xử lý tiếng Việt và không đi qua các bước chọn. Forward Backspace là
chế độ cuối và chỉ cần IBus. Các chế độ khác đi qua từng cổng năng lực và rơi theo thứ tự này:

1. Preedit cần ứng dụng nhận preedit, trừ client XIM khi preedit_for_xim bật. XIM server tự vẽ
   preedit bằng XIMPreeditPosition, nên thiếu bit năng lực không có nghĩa gì ở đó. Thiếu năng lực
   thì yêu cầu đi tiếp.
2. Surrounding ghi ngay từng phím và cần một đường xoá. Danh sách ứng dụng nuốt lệnh xoá (Chrome
   và nhóm Electron) ép Preedit với ứng dụng chưa có luật riêng mà vẫn vẽ được preedit, để từ hiện
   ngay thay vì bị nhân đôi. Nếu không, lượt chọn thử báo cáo chữ quanh con trỏ của ứng dụng, rồi
   tới đường chèn phím của phiên, rồi Backspace chuyển tiếp, vốn không cần báo cáo. Cổng báo cáo
   giữ ý nghĩa của phiên focus hiện tại, nên từ đầu tiên sau khi đổi focus được chọn cùng cách ở
   từng lần thử.
3. Flow cần một đường chèn phím dựng được cho các cụm sửa của nó. Thiếu đường đó thì Forward
   Backspace gõ từ, lần rơi được ghi một lần mỗi phiên, và các từ Flow sau thử dựng lại đường chèn
   nhiều nhất một lần sau mỗi khoảng chờ.
4. Preedit là điểm bắt đầu mặc định. Nếu cổng năng lực của nó không qua, lượt chọn đi tiếp tới
   đường vận chuyển phục vụ được cùng từ đó.

Luật relay cho ô gợi ý inline chạy trước các cổng chế độ: ứng dụng chưa có luật riêng mà tự thêm chữ
gợi ý sau con trỏ, nơi lệnh xoá viết lại sẽ bị bỏ, được hiện Preedit để không cần lệnh xoá đó. Hai
công tắc x11_delete_without_report và preedit_for_xim là phần ghi đè hành vi, không phải chế độ.
Lượt chọn không thêm cách khớp theo tên chương trình; danh sách ứng dụng nuốt lệnh xoá dựng sẵn là
dữ liệu theo tên duy nhất và được giữ nguyên.

Cả năm chế độ luôn có mặt trên mọi bề mặt: hàng chế độ trong cửa sổ cài đặt, bảng chọn App Rules,
nhóm nút chọn chế độ trên panel và phím tắt xoay vòng đều đọc ModeConfig::ALL. Config::menu_modes
chỉ định hình nhóm chế độ trên menu panel, mặc định gồm preedit, surrounding, flow,
forwardbackspace và off. Khóa visible_modes cũ đã bỏ; tệp còn khóa đó vẫn nạp và khóa bị bỏ qua.

## Cây thư mục

```
src/
├── server/             D-Bus: kết nối, bộ lọc thông điệp, signal, PropertyActivate, phím tắt
│   │                   xoay vòng, nạp lại cấu hình (đường phím + vòng chờ + FocusIn), bộ máy
│   │                   cụm sửa (watchdog echo, bộ đệm phím gõ và phát lại, hoãn theo focus và
│   │                   đối chiếu kho tạm), nơi giữ đường chèn phím, đặt tên ứng dụng đang focus
│   │                   (tiện ích Shell trước, rồi xprop)
│   ├── hotkey.rs       phân tích và khớp phím tắt, sổ phím tắt, lối vào ProcessKeyEvent
│   ├── prop.rs         dựng menu panel và PropertyActivate, mở cửa sổ cài đặt qua systemd-run
│   ├── picker.rs       bảng chọn luật theo app: bảng tra IBus ngay tại con trỏ
│   ├── emoji_picker.rs bảng chọn emoji: cùng dạng menu, gõ để tìm
│   └── x11.rs          đặt tên bằng xprop và cache các client đã thấy cho cửa sổ cài đặt đọc lại
├── transport/          trait BackendOps (chỉ cho Backspace và Delete) và các bản cài đặt,
│   │                   chọn một lần mỗi phiên
│   ├── uinput.rs       backend /dev/uinput của hạt nhân, đường dự phòng ở mọi nơi
│   ├── xtest.rs        backend XTest của X11
│   ├── wlr_vk.rs       backend zwp_virtual_keyboard_v1 cho Hyprland và wlroots
│   ├── libei.rs        backend libei qua API trực tiếp của mutter
│   ├── libei_portal.rs nhận phiên qua xdg-desktop-portal RemoteDesktop
│   ├── ei_sys.rs       lớp FFI của libei, nạp lúc chạy
│   └── mod.rs          lượt chọn, thứ tự ưu tiên, nhớ lý do từ chối
├── engine/             máy trạng thái không biết giao thức: phím thành Action
│   ├── mod.rs          trạng thái, chọn chế độ, tên client và app, Backspace, các đường đặt lại
│   ├── process.rs      đường phím: OFF, bỏ qua URL và emoji, Flow, viết lại ở cuối từ
│   ├── surrounding.rs  nhận báo cáo chữ quanh con trỏ, đối chiếu và sửa, đồng bộ từ báo cáo
│   ├── retone.rs       sửa dấu của từ đã chốt (di chuyển con trỏ, có cổng báo cáo)
│   ├── adaptive.rs     chờ thích ứng khi echo của phím chèn về muộn
│   ├── scoring.rs      xếp hạng từ tiếp theo và hợp đồng stupid-backoff của bộ đánh giá
│   ├── helpers.rs      helper dùng chung, kể cả phép thử chế độ xoá chuyển tiếp
│   ├── digit_debug.rs, digit_probe2.rs, x_probe.rs,
│   │   keys_workload_probe.rs, backspace_probe.rs
│   │                   probe chỉ dùng trong test và bản phát lại tests_e2e/keys-test
│   └── tests/          unit test chia theo chủ đề
├── gui/                cửa sổ cài đặt GTK4 sau feature gui
│   ├── mod.rs          trạng thái cửa sổ, đường lưu chung, helper chỉ số combo
│   ├── build.rs        dựng cửa sổ và các trang
│   ├── content.rs      thanh bên, chồng trang, tìm kiếm
│   ├── pages/          12 trang bên (typing, tone, tune, macros, emoji, rules, panel,
│   │                   hotkeys, experimental, other, debugging, about)
│   ├── menu_editor.rs  trình thiết kế menu panel
│   ├── rules_editor.rs trình sửa danh sách luật theo app
│   ├── hotkey.rs       bắt phím tắt và hiện phím
│   ├── pick.rs         widget chọn dùng chung
│   ├── text.rs         tra gui-content.toml và gui-content.en.toml
│   ├── widgets.rs      helper hàng và widget dùng chung
│   ├── log_decode.rs   giải mã dòng nhật ký cho trình xem
│   ├── log_tail.rs     phần đuôi giới hạn theo byte của nhật ký
│   ├── debug_report.rs báo cáo cài đặt để sao chép
│   ├── engine_probe.rs điều có thể biết về bộ gõ từ bên ngoài
│   ├── latency.rs      độ trễ phím đọc lại từ nhật ký của bộ gõ
│   ├── machine.rs      distro, hạt nhân, màn hình nền và phiên bản IBus
│   ├── update_check.rs và update_install.rs  kiểm tra bản phát hành và cài gói cập nhật
│   └── tests/          kịch bản widget chia theo chủ đề
├── bamboo_wrapper.rs   module duy nhất chạm bamboo-core; tự so với last_output của mình
├── appname.rs          tên dùng để viết luật theo app
├── app_tuning.rs       ghi đè theo app trong config.toml
├── macros.rs           macros.toml trong ~/.config/ibus-mangrs/
├── emoji.rs            bảng dựng sẵn và emoji.toml của người dùng
├── learn.rs            cá nhân hoá theo các gợi ý đã chọn
├── predict.rs          mô hình dự đoán n-gram mmap
├── suggest.rs          bảng gợi ý và các hàng dựng sẵn được cache
├── config.rs           config.toml, dùng chung cho bộ gõ và GUI, có migrate tệp cũ
├── golden.rs           bảng golden chạy qua bộ gõ thật, chỉ trong test
├── harness_test.rs     ứng dụng giả chỉ dùng trong test và các test hồi quy của nó
├── ibus_prop.rs        mã khung IBusProperty và IBusPropList cho menu panel
├── ibus_text.rs        mã và giải GVariant cho IBusText và IBusAttrList
├── keymap.rs           keysym X11 thành ký tự, mặt nạ modifier
├── uinput.rs           bàn phím ảo một phím cho Backspace và phím chọn vùng
├── backup.rs           sao lưu và khôi phục cấu hình, macro và bảng emoji
├── debug_log.rs        nhật ký ba mức ở ~/.cache/ibus-mangrs/debug.log
└── user_dirs.rs        xác định thư mục cấu hình, cache và dữ liệu của người dùng
```

Ba cây unit test dưới src/server/tests/, src/engine/tests/ và src/gui/tests/ chia test theo chủ đề;
mod.rs giữ các import và danh sách module, support.rs giữ builder và helper dùng chung. Thư mục
tests_e2e/ giữ các bộ kiểm thử đầu-cuối hộp đen chạy tệp thực thi release thật trên một phiên D-Bus
riêng: mỗi tệp e2e_*.rs là một target test khai báo trong Cargo.toml, common/ giữ khung chạy
chung, và tests_e2e/e2e/run.sh chạy chúng. Một unit test (engine::keys_workload_probe) đọc tệp mẫu
tests_e2e/keys-test; giữ tệp mẫu đó trong kho.

## Nạp lại cấu hình và hợp đồng preedit

EngineHandler::maybe_reload_config xem mtime của tệp cấu hình nhiều nhất mỗi giây một lần và tự
cập nhật mốc sau các lần chính bộ gõ ghi tệp, để nó không nạp lại thay đổi của chính mình. Cấu hình
được nạp lại từ ba đường:

1. sự kiện phím, nơi ProcessKeyEvent kiểm tra cổng trước tiên;
2. vòng chạy, nơi Server::run gọi cùng cổng đó ở mỗi lượt ngoài xử lý thông điệp, nên một thay đổi
   chỉ chuột trong cửa sổ cài đặt vẫn áp dụng dù không có phím nào;
3. FocusIn, nơi mỗi lần đổi focus đọc lại cấu hình.

Cửa sổ cài đặt không có kênh D-Bus tới bộ gõ. Nó ghi config.toml, và lượt chạy vòng làm mọi thay
đổi trong cửa sổ có hiệu lực trong khoảng một giây. Lần nạp lại áp cấu hình và làm mới menu panel
bằng UpdateProperty cho từng mục. GNOME bỏ qua một lần RegisterProperties đầy đủ giữa phiên, nên
chỉ UpdateProperty cập nhật trạng thái hiển thị; RegisterProperties mới chỉ chạy ở đường FocusIn,
nơi panel dựng lại menu.

Action::UpdatePreedit được gửi thành UpdatePreeditText(text, cursor, true, mode) với mode 1
(IBUS_ENGINE_PREEDIT_COMMIT; 0 là CLEAR). Khi ứng dụng đặt lại ngữ cảnh nhập, GTK chốt chuỗi
preedit đang hiện thay vì xóa nó. Module IM của ibus làm việc này trong
ibus_im_context_clear_preedit_text, hàm phát signal chốt khi preedit_mode là
IBUS_ENGINE_PREEDIT_COMMIT; reset, focus-out và handler nhấn nút của GTK đều gọi nó. Bộ gõ phải giữ
những điều sau:

- Handler Reset và FocusOut của chính bộ gõ bỏ phần đang gõ mà không chốt nó (drop_pending_word):
  ứng dụng đã chốt từ rồi, chốt lần nữa sẽ nhân đôi từ. Reset vẫn gửi HidePreedit. FocusOut và
  FocusOutId không gửi signal nào cả (Engine::focus_out gọi drop_pending_word(false)), vì một
  HidePreedit sẽ tới trước khi ứng dụng chốt và xóa từ nó sắp chốt.
- FocusOut và FocusOutId không được chạm cờ enabled của wrapper. Sự kiện focus có thể bị gộp, nên
  một FocusOut không bao giờ có FocusIn sẽ để mọi phím sau đó đi thẳng (PassThrough). Chỉ Disable,
  nút bật tắt trên panel, đặt enabled thành false; FocusIn và Enable khôi phục nó từ cấu hình.
- Ứng dụng chốt đúng chuỗi preedit đang hiện, nên preedit hiện phần mở rộng macro khi phím gõ là
  phím macro (Engine::preedit_text). Nếu không, một cú nhấp chuột sẽ chốt phím tắt thay vì phần mở
  rộng.
- Gõ tắt hiện ngay ở phím cuối của khoá, không phải chờ space, trong mọi chế độ: bộ gõ thay từ
  ngay khi các phím đã gõ khớp một khoá, trừ khi còn khoá dài hơn bắt đầu bằng chính nó (để `tks`
  vẫn gõ được bên cạnh `tk`). Backspace ngay sau lần mở rộng đó xoá phần mở rộng và đưa các phím
  đã gõ bớt phím cuối về làm từ đang gõ (`tks` ra `thanks`, Backspace ra `tk`); phím khác đóng
  cánh cửa đó.
- Cũng vì lý do đó, preedit hiện phần tự trả về phím gốc của từ không phải tiếng Việt. Lần trả về
  dùng phán quyết tiền tố, nên một tiền tố còn hợp lệ như đuo vẫn ghép tiếp thay vì nháy phím gốc.
- HidePreedit giữ mode 0 (CLEAR), nên ẩn ở cuối từ không bao giờ chốt từ cũ.

## Bất biến của tầng xử lý

Những luật này được rút ra từ các lỗi làm sập hoặc làm hỏng chữ thật. Hãy giữ chúng khi sửa code.

### Đường xoá

Gửi DeleteSurroundingText giao thức tới ứng dụng chưa từng gửi báo cáo vùng chữ của nó làm mutter
sập ở g_utf8_offset_to_pointer và đăng xuất người dùng khỏi GNOME. Các luật cứng:

- Không bao giờ xoá giao thức nếu thiếu cả năng lực IBUS_CAP_SURROUNDING_TEXT lẫn báo cáo chữ quanh
  con trỏ thật, và luôn kẹp mọi số ký tự xoá theo báo cáo gần nhất. Ngoại lệ duy nhất là
  x11_delete_without_report, mặc định bật và vẫn tắt được, và nó chỉ áp dụng cho client trực tiếp,
  không qua relay: client đó áp lệnh xoá trong tiến trình của nó, nơi GTK tự kẹp số và lỗi sập
  mutter không thể xảy ra. Ngữ cảnh relay và ngữ cảnh không tên luôn cần báo cáo qua
  Engine::protocol_delete_ok.
- Không bao giờ xoá giao thức hay xoá sửa lỗi trên client relay như gnome-shell, mutter và fake.
- Ứng dụng không có dữ liệu chữ quanh con trỏ, hoặc đã bị phát hiện nuốt lệnh xoá giao thức, nhận
  phím Backspace thật qua đường chèn phím của phiên. Mặc định của uinput là cách 5 ms giữa các lần
  nhấn và 5 ms sau khi viết lại. Ứng dụng bị phát hiện nuốt một lệnh xoá được nhớ suốt phiên, nên
  quay lại nó không làm hỏng từ khác. Một cú nhấp đặt lại ngữ cảnh nhập và quên điều đã học.
- Khi chèn phím, hoãn commit tới khi các echo của phím chèn tới (pending_injected đếm chúng) hoặc
  cửa sổ watchdog hết hạn. Một commit đồng bộ chạy trước đường của compositor, dấu nháy rồi biến
  mất. RewriteByBackspace nhấn k cộng thêm phím rồi chốt lại phần đuôi chung để lệnh xoá rơi đúng
  giữa từ.

### Xử lý cụm phím

Mỗi cụm phím chèn bật watchdog echo riêng cho cụm. Mỗi echo được chờ đặt lại hạn (nhịp cộng thời
gian chờ, với thời gian chờ mặc định bằng cửa sổ echo_stale 5 ms của bộ gõ), và hạn hết coi cụm
là mất, chốt phần an toàn rồi ghi một dòng nhật ký. Các phím gõ trong lúc cụm chưa xong được đệm
lại và phát lại theo thứ tự khi cụm xong, bên trong cổng giữ focus, để một cụm đang lắng không phát
lại nhầm cửa sổ.

Một FocusOut giữa cụm hoặc khi còn từ đang gõ hoãn reset FOCUS_BOUNCE_MS (100 ms). Cùng client
quay lại FocusIn trong khoảng đó thì phần gõ tiếp tục nguyên vẹn. Đổi focus thật thì hủy cụm và giữ phần viết lại đang bay
(StashedRewrite) để đối chiếu với báo cáo chữ quanh con trỏ ở lần focus sau trong vòng 2 s: khớp
thì sửa, lệch thì bỏ, cả hai đều ghi nhật ký.

| Loại ứng dụng | Đường vận chuyển |
|---|---|
| Client GTK3 và GTK4 Wayland qua relay có báo cáo chữ quanh con trỏ | Xoá giao thức |
| Chrome và ứng dụng Electron có báo cáo nhưng nuốt lệnh xoá | Giao thức trước, chèn Backspace sau khi phát hiện lệnh bị nuốt |
| Ứng dụng X11 và XIM không có báo cáo và không có năng lực | Chèn Backspace theo mặc định; Backspace chuyển tiếp tránh phải mở thiết bị |
| Ngữ cảnh relay gnome-shell, mutter và fake không nhận chữ | Backspace chuyển tiếp qua IBus, hoặc không xoá khi chế độ không viết lại |
| Mọi ứng dụng chọn Forward Backspace | Sự kiện Backspace chuyển tiếp qua IBus, chạy được trên relay Wayland nơi chèn phím bị cấm |

### Flow trên relay GNOME

Phím chèn, echo, lệnh xoá và commit đều tới được ứng dụng qua relay, nhưng kênh commit và sự kiện
phím có thể tới lệch thứ tự. Hai luật làm thứ tự an toàn theo thiết kế. Thứ nhất, commit viết lại
được giữ lại ECHO_APPLY_GRACE_MS (20 ms) sau khi echo cuối của cụm được chuyển tiếp, và nhịp vòng
chính phát nó; một lần chốt cưỡng bức khi đổi focus bỏ qua hạn này. Thứ hai, phím kết thúc từ đi
trong chính commit giữ lại đó. Một phím kết thúc chuyển tiếp chạy trước các phím Backspace và lệnh
xoá ăn mất nó; echo của phím kết thúc chèn không bao giờ quay lại qua đường ibus của relay và để
lại echo di chuyển ma làm hoãn các commit sau tới khi có dấu cách tiếp theo.

Hiển thị theo từng phím của Flow dùng cùng cách giữ lại. Phần chênh lệch của mỗi phím (lệnh xoá chèn
cộng một commit giữ lại cho mỗi cụm đang bay) được phát flow_per_key_delay_ms (mặc định 5) sau
phím cuối, nên dấu hiện theo từng phím thay vì đợi hết từ; Backspace chốt cụm đó trước. Đường gộp
thí nghiệm (flow_atomic_rewrite, mặc định bật) viết lại bằng một lệnh xoá giao thức cộng một commit
trong cùng lần phát, nên nó không được chung khung với bất kỳ commit nào của bộ gõ. Một cụm đã chốt
và lệnh xoá tới ứng dụng trên hai kênh riêng, commit có thể thua cuộc đua đó, và lệnh xoá bị đếm
trên chữ không ai hiện. flush_shares_frame chặn đường gộp cho phím có khung sau một lần chốt theo
nhịp; phím đó đi đường theo từng phím có thứ tự. Enter vẫn kết thúc từ Flow qua đường đặt lại khi
gặp phím chỉnh sửa.

### Báo cáo chữ quanh con trỏ bị cũ

Gõ nhanh có thể làm báo cáo chữ quanh con trỏ có trước một commit. Báo cáo được phân loại theo chữ:

1. chữ thật kết thúc bằng phần đuôi từ: khỏe, không sửa;
2. có ký tự thừa ngay trước phần đuôi chung: sửa bằng lệnh xoá hoặc chèn phím;
3. chữ thật chứa phần đuôi từ như một đoạn con vì ứng dụng chèn quanh từ, như gợi ý của Chrome:
   dựng lại phần đang gõ từ chữ thật bằng rebuild_from_text, an toàn vì wrapper tự so với
   last_output của nó;
4. không có phần đuôi từ trong chữ thật: bỏ qua im lặng, vì báo cáo cũ hoặc người dùng đã xoá chữ.
   Coi đây là ứng dụng sửa chữ từng làm tan phần đang gõ và ăn mất ký tự. Báo cáo mà từ không nằm
   sát con trỏ (cách hơn 2 ký tự, như thanh tìm kiếm của Chrome) cũng rơi vào đây.

### Trạng thái màn hình sau Backspace chuyển tiếp

note_backspace_forwarded cập nhật mô hình màn hình. last_char và cửa sổ viết hoa tả bộ đệm của ứng
dụng, không phải điều bộ gõ tin. Mọi Backspace bộ gõ chuyển tiếp, dù không có phần đang gõ, dù một
chế độ uinput đang chạy, hay không có đường xoá, đều cập nhật chúng: last_char theo phần đuôi từ
đã ngắn lại, các đường chuyển tiếp bỏ qua URL và mã emoji sao đúng màn hình, và nó rỗng khi không
rõ ngữ cảnh. Các tính năng ghép cặp theo last_char (-- thành gạch ngang dài, hai dấu cách thành dấu
chấm, nhánh emoji :) không bao giờ được chạy trên ký tự đã bị xoá, vì lệnh viết lại sẽ ghép với
chữ không còn trên màn hình và lệnh xoá đi kèm ăn mất một ký tự thật phía trước. Nhánh emoji chỉ
đưa dấu : mở vào phần đuôi từ khi nó thật sự trên màn hình; dựng lại từ last_char cũ cho lệnh viết
lại một dấu : ma trong số ký tự xoá. Backspace cũng xoá quyết định viết hoa đang chờ của từ, nên
một từ cũ được khôi phục không thừa hưởng chữ hoa của từ vừa bị xoá (`a.b`, hai Backspace, dấu cách
vẫn ra `a `). Lệnh ghép cặp của Flow cũng đòi phím trước khớp khi nền duy
nhất là vùng đã chốt: xoá từ nằm giữa dấu cách rồi gõ dấu cách giữ hai dấu cách như các chế độ
inline, không tạo dấu chấm.

### Sửa dấu của từ đã chốt

Tính năng retone_committed (RetoneMode, mặc định tắt ở trang Dấu & chính tả) sửa dấu của từ đã
chốt thay vì bắt đầu từ mới khi một phím dấu gõ lúc con trỏ ở trong hoặc ngay sau từ đó. Mọi luật
dưới đây để bảo vệ chữ đã có trên màn hình:

- Phím đi tới ứng dụng như chữ thường (Action::Forward kèm PendingRetone). Lệnh viết lại chỉ chạy
  khi báo cáo ngay sau phím có phím đó là ký tự ngay trước con trỏ; từ và số ký tự xoá được đọc từ
  cùng báo cáo đó. Xoá theo điều bộ gõ tin đã ăn nhầm ký tự khi báo cáo cũ tả từ khác, và một từ có
  ký tự nhiều byte mất quá nhiều ký tự trong GNOME Text Editor.
- Không được so phần chữ trước phím. Báo cáo của một cú nhấp có thể mang con trỏ từ trước cú nhấp,
  và cửa sổ báo cáo của ứng dụng có thể đổi giữa hai lần báo, nên so cả văn bản từ chối cú nhấp hợp
  lệ và chỉ số con trỏ trong báo cáo trước phím không có nghĩa.
- Một lần nạp từ cú nhấp (Reset) bỏ qua phép kiểm tra có từ tại con trỏ. Báo cáo của phím mũi
  tên đúng, nên nó vẫn đòi có một từ tại con trỏ; con trỏ có thể đứng yên ở cuối từ (`chao` +
  → + `s` -> `cháo`) mà vẫn tính là đã đặt tới đó. Con trỏ trước chữ đầu của từ (`|chao`) là đầu
  từ, không phải trong hay sau từ, và không bao giờ sửa dấu từ đó.
- Mọi phím chỉnh sửa, Reset, đổi focus hay ký tự khác đều bỏ lần nạp và phím đang chờ; một lần nạp
  sống sót qua Enter sẽ để ký tự đầu của từ sau đi qua thành chữ thường.
- Trong một từ, các chữ sau con trỏ thuộc về từ đó, nên lệnh xoá bắt đầu trước con trỏ
  (DeleteSurrounding với offset âm). Các đường phím nhấn Backspace tại con trỏ và không với tới
  những chữ đó, nên ứng dụng đã bị phát hiện nuốt lệnh xoá giao thức bị bỏ qua với dòng nhật ký
  buf retone skipped why=no_reaching_delete.
- Client đi qua relay (gnome-shell/mutter, Chrome trên Wayland) đặt con trỏ lùi một ký tự sau lệnh
  xoá offset âm đó, nên lệnh commit rơi trước dấu cách (`xin cha|fo` + `f` thành `xinchào  các
  bạn`). Trên ngữ cảnh relay có lệnh xoá giao thức dùng được, tính năng sửa dấu đưa con trỏ tới cuối
  từ trước (ForwardRight(after), dòng nhật ký buf retone caret=end n=…) rồi xoá cả từ bằng lệnh xoá
  thuần trước con trỏ; lựa chọn vị trí con trỏ sau đó di chuyển tiếp từ đó. Lệnh xoá và commit chờ
  báo cáo cho thấy con trỏ đã dời: relay chuyển phím đi đường khác với lệnh xoá giao thức, và xoá
  cùng gói có thể tới khi con trỏ còn giữa từ rồi bị bỏ (`xisnxín chào các cậu`). Client trực tiếp
  vẫn dùng dạng offset âm.
- Terminal cũng ngoài tầm với: phím mũi tên di chuyển con trỏ của readline, nhưng trình mô phỏng
  terminal không bao giờ gửi SetSurroundingText và từ năng lực của nó thiếu bit đó, nên không có
  báo cáo để giữ phím. Một cú nhấp ở đó chọn chữ thay vì di chuyển con trỏ, nên Reset cũng không
  nạp. Dòng nhật ký: buf retone skipped why=no_report ok=0.
- Ứng dụng Qt với tới được: Kate qua Wayland gửi báo cáo mỗi phím và tôn trọng lệnh xoá giao thức,
  kể cả dạng offset (del mode=surrounding offset=-2 n=4 khi con trỏ ở giữa từ), nên tính năng không
  chỉ dành cho GTK.
- Khai báo bit không giống với gửi báo cáo. Client đang focus của ONLYOFFICE khai bit chữ quanh con
  trỏ rồi không gửi dòng st nào, giống Chrome trong Docs. Bằng chứng thật trong nhật ký là thiếu
  dòng st trong cả đoạn của client, không phải từ năng lực.
- Trình soạn trên canvas cũng ngoài tầm với và không phải lỗi. Google Docs trong Chrome báo toàn bộ
  tài liệu như một vùng chọn, bị luật trên bỏ, hoặc chỉ một dấu gạch dưới từ textarea ẩn, không bao
  giờ là cửa sổ chữ thẳng hàng con trỏ, nên không có từ để sửa. Dòng nhật ký: buf retone skipped
  why=no_key_at_caret ok=0 key=…
- Hàng này có bốn lựa chọn (RetoneMode): Off, Mark, MarkLineEnd và KeepPosition. Mọi lựa chọn đang
  bật sửa được khi con trỏ ở trong hoặc ở cuối từ, không bao giờ ở đầu từ; khoá retone_scope cũ đã
  bỏ. Tệp từ thời công tắc bật tắt chứa true hoặc false vẫn nạp qua retone_mode_from_toml, vì lệch
  kiểu sẽ đưa cả cấu hình về mặc định.
- Mark để con trỏ ở cuối từ vừa sửa. MarkLineEnd đi con trỏ tới cuối dòng bằng các phím Right
  chuyển tiếp (Action::ForwardRight, keycode evdev 106). KeepPosition đi ngược con trỏ qua các chữ
  sau con trỏ trong từ bằng các phím Left chuyển tiếp (Action::ForwardLeft, keycode evdev 105), trở
  về chỗ người dùng đã gõ. Giao thức không có cách nào di chuyển con trỏ, và các phím mũi tên tự
  dừng ở cuối dòng. Số phím về cuối dòng là số ký tự của báo cáo từ cuối đoạn viết lại tới ký tự
  xuống dòng tiếp theo, nên cửa sổ báo cáo bị cắt hoặc xuống dòng mềm chỉ có thể đếm thiếu. Commit
  tới trước các phím trên cùng kết nối, điều đó giữ thứ tự.
- Dấu được tính lại trên phần gốc không dấu của từ qua một BambooWrapper tạm (retrack_from_screen).
  Nếu dựng lại từ màn hình đã có dấu, bộ mã hoá lại viết dấu cũ vào phím gốc và phím thêm một chữ.
  Chỉ được đổi dấu, và các kiểu gõ MsLayout cùng VNI tiếng Pháp giữ chữ thường. Dòng nhật ký: buf
  retone mode=… click=… pending=1 và buf retone len=… mode=confirmed.

### bamboo-core và bảng mã

bamboo-core có vài điểm wrapper phải xử lý.

- EditDelta của nó tính theo prev_preedit nội bộ, mà remove_last_output_char không làm mới, nên phím
  sau Backspace xoá một ký tự đã mất. Wrapper tự so với last_output.
- Sau khi một dấu bị gỡ, trạng thái nội bộ vẫn nhiễm và phím sau làm một ký tự ẩn trồi lên. Wrapper
  dùng output_override đang hiển thị và trả về phím gốc cho từ đó.
- Một chữ số dưới Telex hoặc VIQR xóa toàn bộ phần đang ghép. Chữ số và dấu gạch dưới là dấu kết
  thúc từ được chặn trong bamboo_wrapper trước khi tới tầng xử lý, và phím ngoặc thôi làm dấu kết
  thúc khi chế độ ngoặc đang bật. Cách xử lý của bamboo sẽ xóa từ đã chốt.
- Telex w biến đổi nguyên âm bên cạnh (u thành ư, o thành ơ, a thành ă); aa, ee và oo cho â, ê và ô;
  aw cho ă; không có tự động uo thành ươ. Chữ số VNI đi ngay sau nguyên âm cần biến đổi (6 cho â, ê
  hoặc ô; 7 cho ơ hoặc ư; 8 cho ă; 9 cho đ; dấu thanh là 1 tới 5). Kiểu Microsoft thêm nối tiếp
  (ti3ng8 cho tiếng) và không gõ được đ từ d.
- auto_correct, mặc định bật, trả về âm tiết trung gian sai. Khi một chữ số họ VNI không nối được âm
  tiết đã đủ, lần trả về hồi sinh các chữ số đã dùng làm dấu, trừ khi bộ giữ phần ghép xử lý nó.
  Bộ giữ kept_composition của wrapper che cả dạng trả về thô cũ lẫn dạng hiện tại, đặt cờ cho các
  kiểu dấu bằng số (VNI, Telex + VNI, Telex + VNI + VIQR), và chạy trên cả ba đường phát lại thô
  (process_char, dựng lại sau Backspace, replay_raw).
- Âm cuối mở rộng cho g, k, h và nk đứng thay ng, c và nh, để dấu thanh rơi giống nhau trước hay sau
  âm cuối. Âm đầu mở rộng thêm những âm đầu hiếm từ vay: off giữ từ z và p ngoài và không cho f, j,
  w bắt đầu âm tiết; zp cho z và p ghép; fjw thêm f, j và w qua âm đầu mở rộng của bamboo-core; all
  gộp cả bốn. Vì từ bắt đầu bằng f, j hay w khi đó ghép được, should_auto_restore từ chối các tiền
  tố tiếng Anh đó và trả lại phím gốc.
- Hai phán quyết điều khiển wrapper. is_valid_word quyết định mở rộng macro, còn is_valid_prefix,
  vốn cũng nhận trạng thái còn nối được như đuo, điều khiển tự trả về phím gốc cho từ không phải
  tiếng Việt. Cả hai phán quyết sống (BambooWrapper::is_valid và is_valid_prefix) cũng tính
  abbrev_fixed, cùng phán quyết Outcome::Finish mang, nên một chữ viết tắt như ddc thành đc được
  hiện và chốt thành đc ở mọi cuối từ, kể cả khi di chuyển con trỏ hay nhấp chuột.
- Bảng gợi ý và các luật tự trả về giữ từ tiếng Anh nguyên dạng ở cuối từ. Wrapper đọc chữ đã hạ
  chữ thường cho các phép kiểm tra hình dạng, nên một từ tiếng Anh viết hoa có cùng phán quyết với
  từ viết thường.

Có 11 bảng mã từ bamboo-core::encode_charset: Unicode (mặc định), NFD, TCVN3, VNI, VIQR, VISCII, VPS,
CP1258, BKHCM, và hai biến thể Vietware. Việc mã hoá áp dụng cho chữ gửi tới ứng dụng qua
Action::Commit và cho chuỗi preedit hiển thị dựng bởi preedit_display; phần ghép từ bên trong vẫn là
Unicode. Bảng mã cũ đổi số ký tự (ví dụ VNI â thành aâ), nên cả từ hiện tại được viết lại với số ký
tự xoá đúng thay vì phát lại phần chênh lệch Unicode. Unicode giữ đường phát phần chênh lệch.

## Sự thật về giao thức IBus

Những điều này đã được kiểm chứng trên đường truyền. Không cần dò lại.

| Điều | Chi tiết |
|---|---|
| Bus | Bus riêng của ibus-daemon, không phải bus phiên. Connection::open_private(addr) rồi conn.register(); open_private bỏ qua Hello, và mọi lời gọi đều lỗi AccessDenied nếu không register. Địa chỉ lấy từ IBUS_ADDRESS, nếu không thì tệp registry mới nhất trong ~/.config/ibus/bus |
| Bus tối giản | Bus do chính ibus-daemon phục vụ, không phải dbus-daemon đầy đủ: các method quản lý bus như GetConnectionUnixProcessID không tồn tại, và lời gọi method thường từ peer lạ tới tên bộ gõ có thể không được trả lời |
| Trả lời method | Phải trả lời từ bộ lọc thông điệp bằng replace_message_callback và trả về true để nhận thông điệp. Trả lời sau bằng MsgHandler là quá muộn vì libdbus đã trả UnknownMethod; đăng ký object path còn tệ hơn vì vtable của nó nuốt thông điệp |
| CreateEngine | Trả về một object path. Gửi chuỗi làm daemon không dựng được proxy và chỉ có một cảnh báo GLib critical, bộ gõ không bao giờ chạy |
| FocusId và ActiveSurroundingText | Là boolean trên đường truyền (g_variant_get_boolean trong engineproxy.c). Kiểu khác làm daemon cảnh báo và rơi về mặc định. FocusId true làm daemon gửi FocusInId(s path, s client), cách duy nhất để biết ứng dụng nào đang gõ |
| Mã client | gtk4-im:<prgname>, gtk3-im:<prgname>, và fake cho ngữ cảnh phím tắt của daemon. Mọi client XIM dùng mã xim cố định vì ibus-x11 tạo mọi ngữ cảnh nhập với tên đó, nên nó không nêu tên ứng dụng; tiện ích hoặc xprop đặt tên cho chúng khi khớp App Rules (Engine::client_name_is_opaque). fake có thể xen giữa các ứng dụng thật; Engine::set_client bỏ qua nó và chỉ đặt lại khi client thật đổi. Client không gửi FocusInId lẫn tên thì không được đặt tên |
| DeleteSurroundingText | Chữ ký (iu), offset có dấu và số ký tự, không bọc variant; các signal khác bọc tham số trong v |
| IBusText | `('IBusText', @a{sv} {}, 'str', ('IBusAttrList', @a{sv} {}, [attrs]))`; chuỗi tới là trường thứ 2 của tuple trong ibus_text::text_from_variant |
| SetSurroundingText | Chữ ký (v text, u cursor, u anchor) trên object của bộ gõ; nguồn dữ liệu duy nhất cho chế độ Surrounding. Bộ gõ phải phát RequireSurroundingText khi Enable và FocusIn, nếu không module IM của GTK không bao giờ gửi nó |

### Menu panel

- RegisterProperties(v) và UpdateProperty(v) là signal bộ gõ phát trên object path của chính nó;
  daemon chuyển chúng tới panel. Cú nhấp quay lại thành method PropertyActivate(s name, u state).
- RegisterProperties chỉ được phát lại ở Enable và FocusIn. Mọi thay đổi khác tới panel bằng
  UpdateProperty từng mục: cú nhấp, phím tắt và lần nạp lại cấu hình. GNOME bỏ qua một lần đăng ký
  lại đầy đủ giữa phiên, nên menu giữ dấu chọn cũ tới khi đổi focus nếu lần nạp dùng
  RegisterProperties. Cách sửa là cập nhật từng mục.
- GNOME Shell gửi một lời gọi cho từng mục của nhóm nút chọn vừa nhấp: mục được chọn là CHECKED và
  mọi mục anh em là UNCHECKED. Bỏ qua UNCHECKED; làm theo chúng khiến mục anh em cuối luôn thắng.
  Sau một cú nhấp, phát lại UpdateProperty cho mọi con của nhóm nếu không dấu chọn cũ còn lại.
- Nhấp bất kỳ mục nào cũng đóng cả popup vì popupMenu.js gọi itemActivated. Bộ gõ không thể tự mở
  popup panel, nên không có phím tắt mở menu chế độ.
- Popup do người dùng thiết kế: config.menu là cây các config::MenuNode (toggle, radios, action,
  separator, folder), sửa trong cửa sổ cài đặt. Thư mục lồng một cấp; thư mục sâu hơn bị bỏ khi dựng
  menu, nên sửa tay không thể tạo popup không dùng được. Ba nhóm nút chọn (charset, method, display)
  là thư mục sửa được, con của chúng liệt kê các khóa mục hiện theo thứ tự. Thiết kế lưu không có
  con thì hiện như nhóm trước khi có cây (mọi mục, hoặc lựa chọn menu_modes cho display), và phần
  dự phòng display rỗng bỏ cả nhóm thay vì dựng submenu rỗng. Thiết kế vắng, rỗng hoặc không phân
  tích được rơi về Config::default_menu(), dạng đã phát: About, dấu phân cách, nút bật tắt tiếng
  Việt, ba nhóm nút chọn đầy đủ, thư mục cấu hình nhanh dựng từ quick_menu, và Cài đặt. Khóa toggle,
  nhóm radios, action và khóa mục lạ bị bỏ qua. Sổ toggle ibus_prop::QUICK_TOGGLES là nguồn duy nhất
  cho việc dựng toggle và xử lý PropertyActivate; vị trí và thư mục không ảnh hưởng việc định tuyến
  cú nhấp.
- Trình sửa nằm thu gọn ở trang Menu IBus. Nó từ chối xóa mục trên cùng cuối cùng vì popup không
  bao giờ được rỗng, và xóa cả nhóm hay thư mục rỗng khi mục con cuối bị xóa.
- IBusProperty là tuple 12 trường: `('IBusProperty', a{sv} {}, key, type, label:v, icon:s,
  tooltip:v, sensitive:b, visible:b, state:u, sub_props:v, symbol:v)`. Kiểu là NORMAL 0, TOGGLE 1,
  RADIO 2, MENU 3 và SEPARATOR 4; trạng thái là UNCHECKED 0 và CHECKED 1. IBusPropList là
  `('IBusPropList', a{sv} {}, av [props])`.

## Cấu hình

Tệp cấu hình là ~/.config/ibus-mangrs/config.toml, tệp TOML dùng chung cho bộ gõ và cửa sổ cài
đặt, được nạp lại không cần khởi động lại IBus. Nó chuyển thư mục cấu hình unikey và r-unikey cũ.
Giá trị chế độ cũ và dạng công tắc cũ tự chuyển khi phân tích, và khóa lạ bị bỏ qua.

Các khóa lõi gồm enabled, method (telex, vni, viqr, microsoft, telex2, telexvni, telexvniviqr,
vnifrench, telexw), mode (preedit, surrounding, flow, forwardbackspace, off), charset, kiểu đặt dấu,
đặt dấu tự do, tự sửa lỗi, âm cuối mở rộng, âm đầu mở rộng, cách xử lý Backspace, chữ viết tắt, bỏ
qua URL, biến đổi w thành ư và ngoặc, gạch ngang dài, tự viết hoa, hai dấu cách thành dấu chấm,
macro, emoji, ngôn ngữ, phím tắt, ẩn gạch chân, mở lại từ bằng trạng thái gốc, luật theo app và
tinh chỉnh theo app.

Nhóm khóa chữ và macro gồm bypass_url, w2u, bracket, em_dash, auto_capitalize, double_space_period,
macro_enabled, macro_timing, capitalize_macro, macro_in_off_mode, macro_expand_valid_words,
time_format, date_format, language và emoji_enabled. macro_timing chọn cách gõ tắt hiện ra: preview
(mặc định), instant, word_end hoặc preview_after_backspace. bypass_url giữ chữ thô trong một URL thật
(giao thức :// hoặc www., tới hết câu) không thêm dấu và không chạy macro; dấu câu văn xuôi không
bao giờ bắt đầu vùng bỏ qua. time_format và date_format dùng cú pháp strftime của chrono. language
chọn ngôn ngữ cửa sổ cài đặt; bộ gõ bỏ qua nó.

Họ khóa về kiểu gõ gồm tùy chọn macro và các công tắc chữ trong bảng kiểu gõ; bộ gõ áp kiểu gõ và
bảng mã đã chọn qua bamboo_wrapper, và chỉ chốt chữ đã mã hoá.

Các khóa phím tắt và menu gồm cycle_mode_hotkey, enabled_hotkey, app_rule_hotkey, emoji_hotkey,
custom_hotkeys, quick_menu, menu_modes và menu. custom_hotkeys giữ một tổ hợp phím và một action
trong danh sách cố định 18 chức năng cộng các công tắc thí nghiệm đang bật. quick_menu và menu_modes
là mặc định dùng khi popup không có con cho các nhóm đó. menu là Option<Vec<MenuNode>>; hành vi menu
panel được tả ở mục Menu panel.

Luật theo app dùng các mục [[app_rules]] với pattern và mode. Tinh chỉnh theo app dùng khối
[app_tuning."<pattern>"]; khóa không đặt rơi về giá trị chung, nên ứng dụng không tinh chỉnh không có
khối và xóa khóa cuối thì khối biến mất. Bộ gõ chọn luật theo app và tinh chỉnh của nó lúc focus,
trong bảng tra luật đã cache, và mọi hàm đọc thời gian chờ đọc giá trị theo app hoặc giá trị chung.
Không có gì được phân tích trên đường phím. Hai thời gian chờ (echo_stale_ms và idle_commit_ms) cũng nhận số theo app; không còn công tắc bật tắt riêng.

Các khóa thời gian và nhịp gồm backspace_interval_ms, post_delay_ms, unicode_channel,
echo_stale_ms, adaptive_wait_enabled,
idle_commit_ms, flow_per_key_delay_ms, flow_backspace_restore_delay_ms, echo_apply_grace_ms,
key_delete_grace_ms, focus_bounce_ms, marker_wait_ms và forward_repeat_delete. unicode_channel chỉ
nhận kênh commit; giá trị clipboard đã bỏ được phân tích thành commit. echo_stale_ms đặt cửa sổ
echo mất dùng cho các chế độ chèn phím, mặc định 5 ms và tự nới lên bằng vòng khứ hồi echo đo được
cộng 5 ms; quá nhỏ dễ mất chữ, quá lớn làm từ hiện muộn. idle_commit chốt từ preedit đang tạm dừng
sau idle_commit_ms không gõ phím; 0 là tắt và là mặc định. Hai khóa cũ echo_stale_enabled và
idle_commit_enabled vẫn được phân tích nhưng không còn tác dụng. flow_per_key_delay_ms
chỉ chỉnh nhịp hiển thị theo từng phím của Flow, còn các khoảng giữ commit phía server vẫn dùng hằng
số dựng sẵn. flow_backspace_restore_delay_ms chờ Backspace của người dùng trước khi sửa màn hình
Flow muộn. echo_apply_grace_ms giữ commit viết lại sau echo cuối của cụm; key_delete_grace_ms là
cùng khoảng giữ đó cho ứng dụng có báo cáo không bao giờ tả từ của bộ gõ. focus_bounce_ms chờ ngữ
cảnh quay lại sau FocusOut. marker_wait_ms là khoảng dừng giữa dấu chấm thử và các phím Backspace
đi sau. forward_repeat_delete gửi các lần lặp của Backspace đang giữ thành sự kiện phím của chính bộ
gõ sau relay của compositor.

Các khóa giao diện gồm dodge_inline_autocomplete cùng autocomplete_fix, nav_key_while_preedit,
x11_delete_without_report, preedit_for_xim, reopen_last_committed, hide_underline, keep_repeats_raw
và show_toasts. dodge_inline_autocomplete mặc định bật:
phím đi thẳng tới ứng dụng khi gợi ý inline của trình duyệt đang hiện, nên lệnh xoá viết lại không
rơi lên nó. autocomplete_fix chọn cách sửa thanh địa chỉ dùng khi công tắc đó bật. nav_key_while_preedit
chọn forward, swallow hoặc replay cho phím điều hướng đầu tiên khi commit preedit đang chờ trên ngữ
cảnh qua relay; giá trị lạ hành xử như forward. x11_delete_without_report và preedit_for_xim là công
tắc tương thích, cả hai mặc định bật để bản cài mới phục vụ client X11 và XIM. Với
x11_delete_without_report bật, ứng dụng nuốt lệnh xoá giao thức trả giá bằng một ký tự echo ở từ đầu
thay vì một từ hỏng.

Các khóa gỡ lỗi gồm debug_log (mức quyết định), debug_log_text (mức chữ đã gõ, chỉ có hiệu lực khi
debug_log bật), debug_log_keys (mức sự kiện phím, chỉ khi debug_log bật), debug_log_paused (ngừng
ghi, tệp giữ nguyên) và debug_hide_text (công tắc sao chép chỉ ở GUI, được nhớ để cửa sổ mở như lúc
rời). show_toasts chỉ thuộc GUI; bộ gõ không đọc nó. Ý nghĩa từng mức nhật ký nằm ở mục Nhật ký gỡ
lỗi.

### Chờ thích ứng

adaptive_wait_enabled (mặc định bật, có hàng riêng ở trang Tùy chỉnh gõ) cho
engine::adaptive::AdaptiveWait cộng tối đa 30 ms vào các khoảng giữ (echo_apply_grace_ms,
key_delete_grace_ms và post_delay_ms) và tối đa 3 ms vào backspace_interval_ms khi echo của một phím
Backspace chèn về muộn. Các luật:

- Vòng khứ hồi được tính từ phím đầu của cụm, không phải phím cuối, vì phím cuối luôn mới và che
  mất độ trễ quan trọng.
- Chỉ cụm từ hai phím chèn trở lên mới dạy được điều gì. Một phím là dao động và chỉ đánh dấu lần
  viết lại là không yên để nó cũng không giảm thời gian chờ.
- Mỗi mẫu luật có một bộ học riêng, khóa giống rule_tuning; ứng dụng không có luật dùng chung khóa
  rỗng, nên một ứng dụng chậm không làm chậm mọi ứng dụng khác.
- Vòng khứ hồi từ 15 ms trở lên là trễ: phần cộng thêm thành giá trị lớn hơn giữa phần cộng thêm cũ
  cộng 5 và vòng khứ hồi làm tròn lên bội 5 ms, kẹp ở 30 ms, thành sáu mức. Mỗi năm lần viết lại yên
  thì trả lại một mức.
- Giá trị người dùng đặt, kể cả theo app, là sàn. Không khoảng chờ nào vượt ADAPTIVE_TOTAL_MAX_MS
  (200 ms); giá trị lớn như vậy là lựa chọn của người dùng, không phải máy trễ.
- Echo mất không dạy gì; echo_stale_ms trả lời trường hợp đó. Phần cộng thêm chỉ sống trong RAM: tắt
  đi hay khởi động lại bộ gõ là đặt lại.
- Mỗi lần thay đổi ghi một dòng adapt (phần cộng thêm, vòng khứ hồi, why=roundtrip hoặc calm, cỡ
  cụm) khi bật nhật ký gỡ lỗi. Hàng máy chậm ở trang Gỡ lỗi đọc dòng mới nhất vì cửa sổ không đọc
  được bộ nhớ của bộ gõ.

### Ghi đè theo app

app_tuning::Tuning giữ các thời gian chờ và các công tắc, lựa chọn kiểu gõ mà một ứng dụng có thể
khác. Tuning::apply_to phủ chúng lên một bản sao Config chung. Bộ gõ giữ cấu hình chung trong
base_config và, khi luật đang focus đổi trong client_rule_mode, gọi apply_rule_overrides để đặt
wrapper (bamboo_config và method), các cờ đọc theo phím, và set_charset. Việc đó chạy một lần mỗi
lần đổi focus, không bao giờ trên đường phím, và chỉ khi một luật thật sự ghi đè điều gì.
Engine::new tự nó để wrapper như bên gọi đặt (base_ready). Điều gì bộ gõ không đọc theo phím thì
không được mời trong cửa sổ, nên một hàng không đổi gì không thể tồn tại.

### Hàng tinh chỉnh trong menu app

Bảng chọn luật theo app mở bằng Shift+~ (app_rule_hotkey) dưới dạng bảng tra IBus. Bảng đi kèm nhãn
từng hàng (picker_labels): mỗi hàng một chữ số, kể cả hàng tinh chỉnh. Chữ số 1 tới 9 chọn mục của
nó, chữ số của hàng tinh chỉnh mở cửa sổ thời gian chờ, và 0 chọn chế độ cuối. Hàng cuối của bảng,
Tùy chỉnh (PickerKey::Tune, phím tắt s, hoặc Enter trên hàng), mở cửa sổ thời gian chờ của ứng dụng
đang focus thay vì chọn chế độ. Bộ gõ không truyền được tham số cho cửa sổ cài đặt một phiên bản,
nên nó ghi một yêu cầu dùng một lần vào ~/.config/ibus-mangrs/tuning-request (epoch và pattern, hạn
10 s, bị xóa khi lấy) rồi khởi chạy -gui --tuning-window. Cờ đó dựng các widget mà read() cần nhưng
chỉ hiện hộp thoại, và tiến trình thoát khi hộp thoại đóng trừ khi cửa sổ cài đặt đang mở, nên hộp thoại tự chốt lưu
khi đóng (spin update(), rồi save_all()). Một lần mở cửa sổ cài đặt bình thường để lại
main-window-request; tiến trình popup nhận tệp đó, dựng cửa sổ cài đặt, và đóng popup vẫn giữ tiến
trình sống khi cửa sổ đó còn mở. Khi cửa sổ cài đặt đang mở, bộ hỏi vòng 500 ms của nó lấy yêu cầu
và mở hộp thoại đè lên. Khi không có app để đặt tên (không có tiện ích), hàng đó mở cửa sổ ở
--page=tune, vì cả bảng là trình sửa chung duy nhất.

Hai thời gian chờ (echo_stale và idle_commit) và phần chờ thích ứng nằm ngoài cổng thí nghiệm:
hàng của chúng ở trang Tùy chỉnh gõ và bộ gõ đọc chúng như cài đặt thường; idle_commit tắt khi đặt 0.

### Cổng thí nghiệm

experimental_features (mặc định false) là cổng chung chỉ cho flow_report_wait,
forward_report_delete và preferred_backend. Khi cổng tắt, bộ gõ ép ba mục đó về mặc định đã phát
(hai lựa chọn chờ và lệnh xoá báo cáo tắt, backend auto); giá trị đã lưu vẫn nằm trong tệp và áp
lại khi cổng mở, còn GUI khóa ba hàng và hiện mặc định. Ghi đè theo app vẫn áp dụng dù cổng tắt.
Các công tắc thí nghiệm cũ đã ra khỏi cổng và đọc thẳng giá trị cấu hình: flow_per_key_delay_ms,
flow_backspace_restore_delay_ms, nav_key_while_preedit, macro_expand_valid_words, keep_repeats_raw,
suggest_words, suggest_language, flow_atomic_rewrite, retone_committed và wholechar_restore.

preferred_backend chọn auto hoặc một backend chèn phím có tên. auto giữ ma trận theo phiên; backend
có tên dẫn đầu lượt chọn và ma trận dự phòng khi nó không dựng được. Giá trị wholechar_restore xóa
như wholechar, trừ một lần Backspace ngay sau phím đã gỡ dấu (chào + f cho chaof, cậu + j cho câuj,
ấm + a cho áma) thì bật lại phím đó để dấu trở lại trước. Wrapper đặt cờ ở cùng chỗ phát hiện hoàn
tác dấu đơn thuần, và cờ chỉ dùng một lần. Các luật dấu bằng số và từ tiếng Anh tả ở mục bamboo-core
cũng áp dụng ở đây.

### Mở lại từ đã chốt

reopen_last_committed (mặc định bật, ở trang Tùy chỉnh gõ) chỉ là thiết lập toàn cục và nằm ngoài
cổng thí nghiệm. Cuối từ sạch sẽ, wrapper chốt qua bamboo-core rồi giữ các phím gốc người dùng đã
bấm; nó cũng tắt theo dõi toàn văn của bamboo-core vì MăngRS không bao giờ đọc toàn văn được giữ.
reopen_screen thử Engine::reopen_from_stash (wrapper.reopen_last_committed) trước, dựng lại phần đang
gõ từ biến đổi bamboo-core đã lưu khi đầu ra vẫn khớp màn hình, rồi mới rơi về retrack_from_screen.
Kho tạm bị bỏ qua khi từ đang có ghi đè đầu ra, hoàn tác, đuôi chữ thường, sửa tắt, phần đang gõ
được giữ, trạng thái trả lại trực tiếp, màn hình thô hay trạng thái lặp đang chờ.

### Xử lý Backspace của Flow

Một lần Backspace trên từ đã chốt thử trạng thái đã chốt được lưu trước khi bật reopen_last_committed
(xem trên), rồi mới rơi về theo dõi lại màn hình đã ngắn đi (retrack_from_screen), nên phím
dấu sau vẫn sửa được từ. Một phím đã gỡ dấu (chào + f cho chaof) được wrapper xử lý theo cài đặt
Backspace của người dùng giống hệt các chế độ inline: ToneFirst, UnikeyWalk và WholeCharRestore bật
lại phím đó và dấu trở lại; WholeChar xóa một ký tự đang hiện. Lần sửa màn hình được hoãn theo
flow_backspace_restore_delay_ms (mặc định 1 ms; 0 nghĩa là lần đánh thức đầu của vòng chính):
Backspace của chính người dùng xóa, và bộ gõ viết lại vùng đó từ vòng chính. Không thể phát lần sửa
cùng với phím vì phím chèn trong lúc xử lý phím không bao giờ tới ứng dụng; server báo lúc nhả
Backspace (note_backspace_released) và nhịp chỉ chạy khi phím đã nhả, có dự phòng nếu mất tín hiệu
nhả. Nếu phím khác tới trước khi hết hạn, lần sửa đang chờ gộp vào phần chênh lệch ghép bình thường
của phím đó, không chèn thêm. Khi lựa chọn Backspace nhả phím dấu cuối lại ("Khôi phục phím"),
một chữ có dấu mã hoá bảng cũ tính là một ký tự màn hình chứ không theo bề rộng mã hoá, nên `boy1`
rồi Backspace ra `boy`; khi xoá cả chữ có dấu ("Khôi phục dấu"), bề rộng mã hoá được giữ và phím
Backspace chèn thêm chờ tới lúc nhả phím, vì relay làm rơi phím chèn gửi khi Backspace còn nhấn
(`ins ok=0 why=echo_stale`, để lại `boy` thay vì `bo`). Khi client nhận lệnh xoá giao thức và báo
cáo có đủ bề rộng cần xoá, phím nhấn được thu lại và một DeleteBefore xoá cả chữ mã hoá trong cùng
một lượt, không phải chờ nhả phím. ToneFirst và UnikeyWalk đo màn hình đã ngắn đi bằng cách bỏ phím
gốc cuối thay vì một bề rộng cố định, nên `]` hoặc `w` đơn lẻ của Telex 2 xoá cả hai ký tự của chữ
VIQR (`u+`) còn `os` chỉ xoá dấu thanh. Khi lần bỏ đó sắp xếp lại một từ đã khôi phục phím thô với
cùng độ dài (`]d` thành ư, VIQR `u+`), phím gửi tiếp một Backspace và xếp lần sửa vào nhịp nhả phím,
khớp với các chế độ khác. Nhánh đi phím đó cũng phục vụ từ khoá emoji đang mở sau dấu `:`, nên
Backspace cũng lùi một phím thô thay vì xoá cả chữ mã hoá.

Xoá vào một từ đã xong là xóa thường, mỗi Backspace một ký tự. Khi phần đuôi từ rỗng, một Backspace
gỡ một dấu kết thúc khỏi vùng đã chốt mà không chèn phím. Khi chỉ còn một từ trần sau con trỏ, từ
đó được mở lại từ trạng thái đã lưu khi bật reopen_last_committed, hoặc theo dõi lại trên màn hình
(retrack_from_screen) nếu tắt, và trở lại để sửa nguyên vẹn, kể cả dấu;
xóa dấu kết thúc là xóa chứ không phải sửa dấu. Dựng lại hỏng thì đặt lại wrapper thay vì để nó tin
chữ màn hình không giữ, và một vùng đã ghép thành từ thật không bao giờ bị trả về đè lên, nên xóa
chữ không làm sống lại chữ trước đó. Lệnh xoá nằm trong từ; các đoạn chuyển tiếp thô của bỏ qua URL
và emoji bị loại. Lần sửa dấu chỉ chạy trên phím đã gỡ dấu: undo_in_word vẫn bật suốt từ, nên bộ
gõ ghi số phím gốc lúc hoàn tác (undo_key_at) và đòi số đó không đổi; nếu không, một Backspace
thường trong từ đó đánh dấu lại từ thay vì xóa. Cùng lần viết lại hoãn này mang lựa chọn xóa dấu
trước: một Backspace bỏ dấu của từ (tùng thành tung) thay vì mất một ký tự trên màn hình (tùn
thành tùn), và lần sửa cũng chờ nhả phím. Nó chỉ chạy khi wrapper vẫn khớp màn hình đang bị xóa;
một lần sửa bị hủy để wrapper đi trước và đường thường của phím tiếp theo xử lý nó.

### App Rules

Một App Rule khớp chuỗi con không phân biệt hoa thường trên tên ứng dụng đang focus. Đích là
app_name khi có (wayland:<wm_class> hoặc x11:<wm_class>, do tiện ích Shell đi kèm đặt tên trước và
cửa sổ hoạt động của X qua xprop đặt tên sau), và prgname của FocusInId chỉ khi cả hai không đặt tên
ứng dụng. Chỉ việc khớp luật đọc app_name; quyết định đường vận chuyển vẫn dùng chuỗi client, nên
một client qua relay của mutter vẫn giữ cách xoá an toàn sau khi được đặt tên. Client qua relay và
client XIM (mã xim cố định) đều được đặt tên từ tiện ích hoặc xprop; các client còn lại đã mang
prgname trong mã client. Config::default không có luật nào.

Danh sách FALLBACK_NO_DELETE_SURROUNDING dựng sẵn trong bộ gõ (chrome, chromium, electron, code,
brave, msedge, vivaldi, slack, discord) ép Preedit ở đó vì chúng nuốt lệnh xoá giao thức; đó là lưới
an toàn, không phải luật của người dùng. Server ghi các client đã thấy (50 client mới nhất) vào
~/.cache/ibus-mangrs/clients cho bảng chọn thêm nhanh trong cửa sổ cài đặt.

### Thiết bị uinput

/dev/uinput cần luật udev 70-uinput.rules, do scripts/install.sh cài vào /etc/udev/rules.d/ và
PKGBUILD cài vào /usr/lib/udev/rules.d/. Trình cài xóa tệp 80-uinput.rules cũ. Quyền uaccess theo
phiên mà luật cấp là chủ đề của SECURITY.md. Bộ gõ thử mở lại thiết bị mỗi 2 s khi mở hỏng
(Uinput::device, RETRY) vì ACL có thể tới sau khi bộ gõ khởi chạy, và một kết quả không có thiết bị
đã cache sẽ tắt chèn phím suốt phiên; server kiểm tra lại cờ trên đường phím. Thiết bị chỉ đăng ký
các keycode Backspace và Delete. Hạt nhân này từ chối UI_DEV_SETUP với EINVAL, nên Uinput::open dùng
đường cũ: ghi thẳng struct uinput_user_dev vào file descriptor, rồi UI_DEV_CREATE. Forward Backspace
không cần những thứ này vì lệnh xoá của nó đi bằng sự kiện phím chuyển tiếp qua IBus.

## Đường chèn phím

Các chế độ viết lại chữ ngoài kênh IM (lần viết lại của Flow, đường dự phòng Backspace cho ứng dụng
nuốt lệnh xoá, các lần viết lại inline không báo cáo) nhấn phím thật qua một trong bốn backend sau
trait BackendOps trong src/transport/. Tập method của trait là danh sách trắng: Backspace và Delete.
Chữ đã chốt luôn đi kênh IM, nên không backend nào gõ được chữ.

| Backend | Với tới | Chọn khi |
|---|---|---|
| libei | GNOME/mutter 51+ qua API EI receiver trực tiếp, và compositor chỉ mở portal qua org.freedesktop.portal.RemoteDesktop và ConnectToEIS | bậc cuối của danh sách Wayland không phải mutter, sau các đường vận chuyển không hỏi quyền; không bao giờ tự chọn trên GNOME vì phiên đang giữ hiện biểu tượng chia sẻ màn hình và mutter 51 có thể sập khi client EI biến mất |
| wlr-virtual-keyboard | Hyprland và compositor wlroots qua zwp_virtual_keyboard_v1 | Wayland, không phải mutter |
| uinput | mọi phiên Linux qua /dev/uinput của hạt nhân | ưu tiên trên GNOME Wayland; dự phòng ở nơi khác, cần thuộc nhóm input |
| xtest | phiên X11 với Xorg thật | lựa chọn đầu của X11, không cần thiết bị, nên tài khoản thường gõ được mà không cần nhóm input |

Cách chọn: preference_order() đọc phiên lúc khởi chạy và đi danh sách qua các constructor; loại không
dựng được bị từ chối. FocusIn là đường áp cấu hình duy nhất chọn lại, với lý do từ chối được xóa;
đường nạp lại theo mtime và đường property của panel áp cấu hình mà không chạm nơi giữ. Một backend
đang giữ mà khỏe được giữ nguyên mỗi khi lượt chọn đi tới loại của nó, nên đổi focus và lưu cấu
hình không thể đổi qua đổi lại việc mở backend (phiên mutter, thiết bị hạt nhân, kết nối X) sau lưng
bên gọi. Backend chết vẫn đi tiếp, và loại ưu tiên cao hơn vẫn thay được loại đang giữ khi constructor
của nó dựng được. Việc từ chối uinput được thử lại mỗi phím vì ACL của logind có thể tới sau khi
khởi chạy, còn các lý do từ chối khác dính tới lần chọn lại FocusIn sau, vì constructor của chúng
đắt hoặc cố định theo môi trường. Lệnh cấm chèn phím trên relay mutter (injection_forbidden) áp ở
tầng xử lý cho mọi backend mà bộ gõ tự chèn phím; các backend do compositor định tuyến (libei và
wlr-virtual-keyboard) được miễn qua injection_relay_safe, vì compositor định tuyến sự kiện của
chúng nên cuộc đua relay mà lệnh cấm phòng ngừa không thể xảy ra. libei.so.1 là phụ thuộc chỉ dùng
lúc chạy, nạp bằng dlopen: bộ gõ dựng và chạy được khi không có nó, và backend libei đơn giản không
bao giờ bật.

### Tương tác với tự lặp phím

Mỗi lần nhấn và nhả phím chèn đặt lại máy trạng thái lặp bàn phím của compositor. mutter theo dõi sự
kiện phím cuối nó thấy để lặp, nên lần nhấn Backspace chèn chiếm chỗ lặp và lần nhả tức thì hủy hẹn
giờ của phím đang giữ thật. Một nguyên âm giữ trong chế độ viết lại theo từng phím (Flow, Forward
Backspace) tới bộ gõ thành một lần nhấn cộng đúng một lần lặp, lần lặp kích hoạt viết lại dấu, rồi im
lặng tới khi nhả phím; bộ gõ không nhận thêm lần lặp nào. Backspace giữ trong ngữ cảnh không chèn
phím vẫn lặp tiếp, và cùng ứng dụng đó đổi sang Surrounding lặp bình thường vì xóa giao thức không
chèn phím. Probe của bộ gõ xác nhận không có gì phía bộ gõ chặn lần lặp: preedit tiếp tục dài ra khi
lần lặp được gửi tới.

Hệ quả: nguyên âm giữ bị đứng ở cặp đã ghép (o thành ô) trong các chế độ có chèn phím. Không sửa
được từ phía bộ gõ: IBus không mang cờ lặp, lần tự lặp đầu không phân biệt được với lần nhấn thứ hai
có chủ đích, và tránh chèn phím sẽ đổi hợp đồng xoá của Flow. Không được tạo phím giả để sửa. Cách
né là chọn chế độ theo app: ứng dụng tôn trọng lệnh xoá giao thức lặp bình thường ở Surrounding.
Công tắc keep_repeats_raw (mặc định tắt) là cách né chủ động: một lần tự lặp bị phát hiện (cùng ký
tự, cách nhau ít nhất 400 ms, rồi nhịp đều trong lúc giữ) bỏ qua ghép và phát chữ thô, nên không có
viết lại và không chèn phím nào chạy trong lúc giữ. Ở Flow, công tắc còn giữ một lần nhấn cùng ký tự
sau khi nhả phím ở dạng thô tới lúc phím nhả: nhấn nhanh ghép khi nhả phím, còn giữ phím thì phát thô
ngay từ lần nhấn đầu. Xem lại chỉ khi mutter hoặc IBus thượng nguồn đổi luật rằng sự kiện phím do IME
tạo ra không được đặt lại hẹn giờ lặp của phím đang giữ thật.

## Ranh giới an ninh

SECURITY.md là bản tuyên bố về ranh giới tin cậy, năng lực và rủi ro còn lại. Mục này chỉ liệt kê
những gì một thay đổi code phải giữ. Tập method của BackendOps (Backspace và Delete) là danh sách
trắng an ninh: thêm thao tác là thay đổi có ý nghĩa an ninh, phải đi kèm điểm gọi và cập nhật test,
và thiết bị uinput chỉ đăng ký các keycode đó, nên hạt nhân áp cùng giới hạn trên đường chèn phím.
Không bao giờ nhận quyền lớn hơn một tiến trình thường của tài khoản người dùng đã có, dù đó là
đăng ký bộ gõ IBus, XTEST hay XRecord, hay cấu hình nạp lại được; thiết kế helper setuid đã được
cân nhắc và bị từ chối vì đúng những lý do đó. Ba mức nhật ký được tả dưới đây.

## Nhật ký gỡ lỗi

Nhật ký nằm ở ~/.cache/ibus-mangrs/debug.log. Nó có ba mức. Mức quyết định (debug_log) chỉ ghi
quyết định của bộ gõ: con trỏ, kích thước, số ký tự xoá và các giá trị tương tự, không bao giờ ghi
chữ đã gõ, nên có thể đính nguyên vào báo lỗi. Mức chữ đã gõ (debug_log_text, chỉ có hiệu lực khi
mức quyết định bật) thêm chữ quanh con trỏ và phần chênh lệch đối chiếu cho báo lỗi mất hoặc sai
chữ, và không được đính vào issue. Mức sự kiện phím (debug_log_keys, cũng chỉ khi mức quyết định
bật) thêm một dòng mỗi sự kiện phím (keyval và state) để gỡ lỗi chính đường nhập. Các dòng commit
bị hoãn chỉ ghi độ dài.

Mỗi dòng có dạng <epoch_ms> <tag> <key>=<value> …, tag thuộc tập đóng trong debug_log::TAGS, và ok=0
đánh dấu thất bại. Một unit test đi qua src/ và fail khi chuỗi hằng của lời gọi ghi nhật ký không mở
đầu bằng tag, nên một dòng mới không thể tự đặt cách viết. Các dòng giống hệt nhau được bộ ghi gộp:
đoạn lặp ghi một lần, và dòng kết thúc đoạn đi sau một dòng tóm tắt mang rep=<n>. Một lần đổi qua lại
giữa hai trạng thái là hai dòng vì trạng thái thật sự đổi. Tệp chỉ được ghi nối tiếp: trình đọc như
trang Gỡ lỗi theo nó bằng offset, nên không được ghi đè phía sau. Tệp bị xóa và bắt đầu lại khi quá
25 MB, không giữ bản sao cũ. debug_log_paused dừng bộ ghi và giữ nguyên tệp trong khi các công tắc
mức vẫn nằm trong config.toml. debug_hide_text che chữ trong báo cáo sao chép theo mặc định; con mắt
cạnh nút sao chép để lộ nó.

Các câu hỏi thường gặp trả lời bằng một lệnh grep:

| Câu hỏi | Grep |
|---|---|
| Đường xoá đã làm gì? | grep ' del ' |
| Chọn đường vận chuyển nào, vì sao? | grep 'ctx backend=' |
| Báo cáo tới có trạng thái sai không? | grep ' st ' |
| Vì sao commit bị hoãn hoặc giữ lại? | grep ' buf commit=' |
| Phím tắt nào đã chạy? | grep 'ctx hotkey=' |
| Mọi thất bại, bất kể họ nào | grep ' ok=0' |
| Ứng dụng khai gì về chữ quanh con trỏ? | grep 'ctx caps=' |
| Ứng dụng này có nuốt lệnh xoá viết lại không? | grep 'mode=swallowed' |
| Phần chờ thích ứng có đổi không, vì sao? | grep ' adapt ' |

SIGTERM và SIGINT thoát sạch. Tên tiến trình bị cắt ở 15 ký tự, nên pkill -x ibus-engine-man khớp bộ
gõ mà không khớp shell.

## Kiểm thử

Các bộ unit test nằm ở src/engine/tests/, src/gui/tests/ và src/server/tests/, với các bảng golden
trong src/golden.rs chạy qua bộ gõ thật vào một bộ đệm ứng dụng mô phỏng. src/harness_test.rs và
src/harness_test/ giữ ứng dụng giả chỉ dùng trong test (bộ đệm, con trỏ, preedit) và các test hồi
quy của nó. Các bộ tests_e2e/ mặc định bị bỏ qua và chạy tệp thực thi release trên một phiên D-Bus
riêng với cấu hình tạm, không bao giờ dùng bus phiên của người dùng và không chạm gì ngoài thư mục
tạm. scripts/gui-test.sh đưa các kịch bản GTK sang một màn hình broadway dùng xong bỏ; bộ test fail
khi GTK không khởi chạy được và khi màn hình là màn hình nền thật, nên lần chạy xanh có nghĩa các
widget đã được dựng, hiện và thao tác. Broadway chứng minh widget, không chứng minh cách bố trí hay
diện mạo trên Wayland. Lệnh cổng kiểm và luật đóng góp nằm ở [CONTRIBUTING.md](../CONTRIBUTING.md).

## Những điểm lạ đã biết

- Tiến trình con systemd-run có thể thành xác zombie trong ps. open_settings khởi chạy cửa sổ cài đặt
  qua systemd-run --user để cửa sổ sống sót khi khởi động lại ibus và cgroup của daemon bị dỡ.
  Bộ gõ không bao giờ chờ helper đó, nên nó có thể nằm lại thành tiến trình không hồn sau khi thoát;
  cửa sổ cài đặt không phải con của bộ gõ. Đường dự phòng gọi thẳng khi không có trình quản lý
  systemd của người dùng cũng để lại con trực tiếp như vậy. Đó chỉ là bề ngoài, không có nghĩa bộ gõ
  sập.
- NoReply từ peer không phải daemon vẫn chưa rõ. Một dbus-send từ kết nối mới tới tên bộ gõ trên bus
  sống không nhận được trả lời nào, kể cả UnknownMethod tự động, cho một method riêng và cho
  Introspect, trong khi bộ gõ vẫn chạy bình thường và phím vẫn vào. Điều này thấy với một tiến trình
  bộ gõ cũ; hãy thử lại sau khi khởi động lại bộ gõ sạch trước khi dựa vào hoặc loại bỏ lời gọi của
  bên thứ ba tới bộ gõ.
- Tệp registry cũ tích tụ trong ~/.config/ibus/bus/ từ các daemon trước. Tệp khớp với daemon đang chạy
  (có IBUS_DAEMON_PID bên trong) được dùng làm địa chỉ bus.

## Đọc tiếp

[FEATURES-vi.md](FEATURES-vi.md) tả hành vi người dùng thấy của từng tính năng.
[SECURITY.md](../SECURITY.md) nói bộ gõ được phép làm gì và vì sao.
[CONTRIBUTING.md](../CONTRIBUTING.md) nói cách dựng, chạy cổng kiểm và gửi pull request.
