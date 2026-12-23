# Nhật ký thay đổi / Changelog

## 1.3.1 — 2026-12-23

### Sửa / Fixed
- Lời báo của phần mềm (cửa sổ đã ở ô đầu, không có gì để hoàn tác, bật tắt tự động, phím bị chiếm…) nay do phần mềm tự hiện ở phía dưới màn hình đang dùng. Trước đây chúng đi qua thông báo của Windows nên không hiện khi thông báo của Windows bị tắt.
  Messages of the app (already in the first cell, nothing to undo, auto on or off, shortcuts taken…) are now shown by the app itself at the bottom of the monitor in use. They used to go through Windows notifications and never appeared when those are switched off.

## 1.3.0 — 2026-12-23

Đổi được phím tắt, để yên riêng một cửa sổ, hoàn tác nhiều bước, và Cài đặt gọn hơn.
Shortcuts you can change, leaving a single window alone, undo in several steps, and simpler settings.

### Thêm / Added
- Trang Phím tắt: đổi, tắt hoặc trả từng phím về mặc định; ghi rõ phím nào đang bị chương trình khác dùng.
  A Shortcuts page: change, switch off or reset each shortcut; it shows the ones another program holds.
- "Để yên cửa sổ này" (Win+Alt+V) cho một cửa sổ, tới khi nó đóng hoặc phần mềm thoát. Bấm lại thì cửa sổ được xếp trở lại.
  "Leave this window alone" (Win+Alt+V) for one window, until it closes or the app exits. Press again to arrange it again.
- "Đưa lên ô đầu" (Win+Alt+X): cửa sổ đang dùng nhận ô đầu.
  "Move to the first cell" (Win+Alt+X) gives the window in use the first cell.
- Hoàn tác lùi được tới 20 bước.
  Undo goes back up to 20 steps.
- Trang Ứng dụng có danh sách cửa sổ không được xếp kèm lý do, và nút xếp lại hoặc đổi vai trò ngay tại đó.
  The Apps page lists the windows that are not arranged, with the reason and a button to change it.
- Tổng quan có nút "Đặt lại tỉ lệ". Menu vai trò có mục quên cỡ tối thiểu đã học của riêng ứng dụng đó.
  Overview has a "Reset the ratios" button. The role menu can forget the learned minimum size of one app.

### Thay đổi / Changed
- Bấm Sắp xếp thêm lần nữa không còn đổi chỗ cửa sổ; việc đó nay là lệnh "Đưa lên ô đầu".
  Pressing Arrange again no longer swaps windows; "Move to the first cell" does that now.
- Hai công tắc kiểu chia và kích thước gộp thành một lựa chọn: Theo ứng dụng, Ô đều nhau, Cố định. Lựa chọn cũ được giữ.
  The layout and size switches are now one choice: By app, Even cells, Fixed. Your old choice is kept.
- Luôn tôn trọng cỡ tối thiểu của ứng dụng (bỏ công tắc).
  Minimum sizes of apps are always respected (the switch is gone).
- Bỏ mức 25% khi đưa về giữa; ai đang dùng mức này vẫn giữ được. Nút × ở trang Ứng dụng chỉ hiện khi đã chọn vai trò.
  The 25% bring-back size is no longer offered, but kept for those who use it. The × on the Apps page shows only for a chosen role.

### Sửa / Fixed
- Chế độ tự động và việc tự đưa cửa sổ khuất về giữa không còn ngừng lại khi có chương trình cứ hiện rồi ẩn cửa sổ, hoặc đổi tiêu đề liên tục.
  Auto mode and bringing back windows out of sight no longer stall while some program keeps showing and hiding a window or changing its title.
- Khi bật tự động, mở một cửa sổ chỉ tính là một bước hoàn tác; lần Sắp xếp không làm gì di chuyển thì không tính.
  In auto mode, opening a window is a single undo step; an arrange that moves nothing does not count.

## 1.2.0 — 2026-12-23

"Đưa về giữa" không còn làm cửa sổ bị loại khỏi lần sắp xếp sau; cửa sổ Cài đặt áp dụng ngay và có hình xem trước.
"Bring to the middle" no longer leaves a window out of the next arrange; Settings apply at once and show a preview.

### Thêm / Added
- Trang Bố cục có hình xem trước kết quả; mẹo đổi theo việc đang bật hay tắt tự động.
  The Layout page shows a preview; the hints follow whether auto mode is on or off.
- Khi tắt tự động, đổi cài đặt bố cục thì các màn hình đã xếp đổi theo ngay; không áp dụng được thì có lời nhắc bấm Sắp xếp.
  With auto mode off, layout settings update the monitors already arranged; otherwise a message says to press Arrange.
- Cửa sổ có sẵn mà nằm khuất cũng được tự cứu khi mở lại từ thu nhỏ hoặc khi chuyển sang nó.
  Windows out of sight are also rescued when restored or switched to.
- Hỏi lại trước khi quên những gì đã học. Nút "Đưa về giữa" ghi tên cửa sổ sẽ được đưa về.
  Asks before forgetting what was learned. The "Bring back" button names the window.
- Trong Cài đặt: kéo được thanh cuộn, dùng được phím mũi tên, PgUp, PgDn, Home, End; Tab tới được dòng đang khuất.
  Settings: draggable scroll bar, arrow, PgUp, PgDn, Home, End keys; Tab reaches rows out of view.

### Sửa / Fixed
- Cửa sổ đã đưa về giữa (do người dùng hay do máy tự cứu) được xếp vào ô như mọi cửa sổ khác khi bấm Sắp xếp. Khi bật tự động, nó đứng yên tới lần bấm đó.
  A window brought to the middle goes back into the layout on the next Arrange; auto mode leaves it alone until then.
- Đưa về giữa giữ nguyên cỡ nếu đang vừa, chỉ đổi khi quá to hoặc quá nhỏ, và đưa cửa sổ lên trên các cửa sổ khác.
  Bringing a window back keeps a handy size and raises the window above the others.
- Hoàn tác trả lại cả vị trí, tỉ lệ, kiểu chia và thứ tự ô; không còn bị đẩy lại vào ô ngay sau đó; máy tự cứu cửa sổ không làm mất bước hoàn tác.
  Undo restores positions, ratios, layout and cell order, is no longer overridden, and survives an automatic rescue.
- Sắp xếp từ khay hay Cài đặt dùng đúng màn hình của cửa sổ vừa dùng, khớp với hình xem trước.
  Arranging from the tray or Settings uses the monitor of the last used window, as in the preview.
- "Kiểu chia khác" nói đúng lý do khi không đổi được. Một lệnh chỉ còn một tên: "Sắp xếp mọi màn hình".
  "Next layout" gives the right reason when it cannot change. One name for "Arrange every monitor".
- Trang Ứng dụng xếp theo tên nên các dòng không nhảy chỗ. Cửa sổ Cài đặt tự thu nhỏ cho vừa màn hình thấp.
  The Apps page is sorted by name so rows stay put. The Settings window shrinks to fit low screens.

## 1.1.1 — 2026-12-21

### Sửa / Fixed
- WindowArranger.exe chạy được trên máy chưa cài Microsoft Visual C++ Redistributable (trước đó cần VCRUNTIME140.dll).
  Runs on machines without the Microsoft Visual C++ Redistributable (previously needed VCRUNTIME140.dll).

## 1.1.0 — 2026-12-20

Viết lại bằng Rust (như Gõ Việt), bộ xếp thông minh hơn, có cửa sổ Cài đặt.
Rewritten in Rust (like Gõ Việt), a smarter arranger, and a settings window.

### Thêm / Added
- Cửa sổ Cài đặt tự vẽ, cùng phong cách với Gõ Việt: thanh bên, 5 trang (Tổng quan, Bố cục, Màn hình, Ứng dụng, Giới thiệu), sáng/tối theo Windows, sắc nét ở mọi tỉ lệ màn hình, dùng được bằng bàn phím (Tab, Space, Enter, Esc). Mở bằng cách chạy lại exe hoặc chọn "Cài đặt…" ở khay.
  Self-drawn settings window in the Gõ Việt style: sidebar, 5 pages, light/dark, sharp at any scale, keyboard friendly.
- Hình xem trước bố cục của màn hình đang dùng, cập nhật mỗi giây.
  Live preview of the current monitor's layout.
- Hồ sơ khoảng 95 ứng dụng thường gặp (thiết kế, soạn mã, trình duyệt, văn phòng, dòng lệnh, trò chuyện…): mỗi loại có cỡ dễ dùng và vai trò mặc định riêng.
  Profiles of about 95 common apps with a comfortable size and default role per kind.
- Chọn kiểu chia bằng chấm điểm: thử nhiều kiểu (cột, hàng, ô chính + cột, ô chính + hàng, lưới) và giữ kiểu hợp nhất với các ứng dụng đang mở.
  Layout chosen by scoring several shapes against what the open apps need.
- Giữ chỗ quen: mỗi cửa sổ vào ô gần chỗ nó đang đứng; cửa sổ mới nhận ô còn trống. Bấm sắp xếp lần nữa khi mọi thứ đã đúng chỗ thì cửa sổ đang dùng lên ô đầu.
  Windows keep their place; a new window takes the free cell; pressing again moves the active window first.
- Tỉ lệ đã học được nhớ theo nhóm ứng dụng (không chỉ theo hình dạng) và đi theo ứng dụng khi đổi ô.
  Learned ratios belong to the group of apps and follow each app when cells swap.
- Học cỡ tối thiểu của từng ứng dụng và chia ô quanh nó.
  Learns each app's minimum size and lays out around it.
- Quá nhiều cửa sổ thì cửa sổ dư dùng chung ô cuối (số ô tối đa: Tự động, 3, 4, 6, Tất cả).
  Extra windows share the last cell (most tiles: auto, 3, 4, 6, all).
- Phím Win+Alt+W: đổi lần lượt các kiểu chia; dừng ở kiểu nào thì nhớ kiểu đó cho số cửa sổ ấy.
  Win+Alt+W cycles layouts and remembers the one you stop at.
- Kéo cạnh cửa sổ khi tự động đang tắt cũng được học ở lần sắp xếp tiếp theo.
  Edge drags are learned on the next arrange even with auto mode off.
- Ứng dụng lạ không có nút phóng to được coi là hộp thoại và để yên; tiện ích nhỏ (Máy tính…) mặc định để yên.
  Unknown apps without a maximize button are left alone, like small tools.
- Đưa cửa sổ về giữa (Win+Alt+C, menu khay, nút trong Cài đặt): cửa sổ quá to, quá nhỏ, phóng to hay lạc ra ngoài màn hình trở về dạng cửa sổ thường, chiếm 75% diện tích màn hình (chọn được 75%, 60%, 44% tức crop 1,5x, 25%) và nằm giữa. Ứng dụng có cỡ cố định thì giữ cỡ. Cửa sổ được đưa về sẽ được để yên cho tới khi chủ động sắp xếp; Win+Alt+Z trả về như cũ.
  Bring a window to the middle (Win+Alt+C): back to a normal window, 75% of the screen area (or 60%, 44% = 1.5x crop, 25%), centred; then left alone until arranged on purpose.
- Tự cứu cửa sổ mới mở to hơn màn hình hoặc lạc ra ngoài (bật sẵn); sau khi cắm, rút màn hình thì mọi cửa sổ bị bỏ lại ngoài màn hình được đưa về.
  New windows that open bigger than the screen or outside it are brought back by themselves; so are windows left outside after the monitors change.
- Desktop ảo (Desktop 1, 2, 3…): mỗi desktop giữ bố cục riêng, cửa sổ ở desktop khác không bao giờ bị di chuyển; chuyển cửa sổ sang desktop khác thì desktop cũ tự xếp lại.
  Virtual desktops: each keeps its own layout; windows on other desktops are never moved.
- Dàn cửa sổ sang màn hình còn chỗ (bật sẵn): khi sắp xếp mọi màn hình (Win+Alt+S), cửa sổ phải dùng chung ô được chuyển sang màn hình còn trống; cửa sổ đang dùng không bị đổi màn hình.
  Arranging every monitor spreads windows that would share a cell to monitors with room.
- Trang Cài đặt "Màn hình": sơ đồ mọi màn hình kèm bố cục từng cái, desktop hiện tại, và các lựa chọn trên.
  New "Displays" settings page.
- Tham số `--settings`, `--settings-bg`, `--quit`, `--demo`, `--capture-ui`, `--export-icon`, `--only-title` (chế độ thử).
  New command-line switches.

### Thay đổi / Changed
- Cài đặt lưu ở `%APPDATA%\SapXepCuaSo\config.ini`. Lần chạy đầu lấy lại khoảng cách, chế độ tự động, ngôn ngữ và vai trò từ registry của bản 1.0 (khoá cũ không bị xoá). Tỉ lệ đã học của bản 1.0 không mang sang vì nay được nhớ theo nhóm ứng dụng.
  Settings move to a config file; 1.0 settings are imported once; 1.0 learned ratios are not carried over.
- Vai trò "Bỏ qua" nay gọi là "Để yên"; "Phụ" nay là "Cột phụ".
  Role names clarified.
- Exe tự vẽ biểu tượng; không cần .NET Framework.
  No .NET Framework needed.

### Giữ nguyên / Kept
- Phím tắt Win+Alt+A/S/Z/Q/E, tham số `--now`, `--all`, `--dry`, `--lang=en|vi`, mục khởi động `SapXepCuaSo`. Bản 1.0 và 1.1 không chạy cùng lúc (cùng khoá `Local\SapXepCuaSo`).

## 1.0.0 — 2026-12-05

Bản đầu tiên phát hành: một tệp C# dựng bằng `csc.exe`, song ngữ Anh–Việt.
First release: one C# file built with `csc.exe`, English–Vietnamese.
