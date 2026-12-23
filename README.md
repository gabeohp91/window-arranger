# Window Arranger

**Tiếng Việt** · [English](#english)

Trình **tự động sắp xếp cửa sổ cho Windows 10/11**, nằm ở khay hệ thống. App giữ cửa sổ trên mọi màn hình luôn xếp gọn cạnh nhau. Mỗi khi bạn mở, đóng, thu nhỏ hay chuyển một cửa sổ, màn hình tự xếp lại. App biết từng loại ứng dụng cần bao nhiêu chỗ, nhớ tỉ lệ chia bạn đã kéo, và đưa được cửa sổ quá to, quá nhỏ hay bị lạc ra ngoài màn hình về giữa.

- Một tệp exe khoảng 930 KB, viết bằng Rust, gọi thẳng Win32: không cần runtime, bộ cài hay quyền quản trị, không chèn mã vào ứng dụng khác.
- Hỗ trợ nhiều màn hình với độ phóng khác nhau, màn hình ngang, dọc và siêu rộng, cùng desktop ảo của Windows (Desktop 1, 2, 3…).
- Có cửa sổ Cài đặt tự vẽ, chế độ sáng và tối theo Windows, song ngữ Việt – Anh.
- Phiên bản 1.3.0 · Giấy phép MIT.

## Mục lục

- [Tính năng](#tính-năng)
- [Cài đặt](#cài-đặt)
- [Phím tắt](#phím-tắt)
- [Cửa sổ Cài đặt và menu khay](#cửa-sổ-cài-đặt-và-menu-khay)
- [Cách chọn bố cục](#cách-chọn-bố-cục)
- [Dòng lệnh](#dòng-lệnh)
- [Nơi lưu cài đặt](#nơi-lưu-cài-đặt)
- [Biên dịch từ mã nguồn](#biên-dịch-từ-mã-nguồn)
- [Gỡ cài đặt](#gỡ-cài-đặt)
- [Giới hạn](#giới-hạn)
- [Giấy phép](#giấy-phép)

## Tính năng

- **Chế độ tự động:** một màn hình được xếp lại khi tập cửa sổ trên đó thay đổi. App toàn màn hình (game, video) không bao giờ bị động vào.
- **Chọn kiểu chia bằng chấm điểm:** app thử nhiều kiểu (cột, hàng, ô chính kèm cột, ô chính kèm hàng, lưới) rồi giữ kiểu hợp nhất với các ứng dụng đang mở. Khoảng 95 ứng dụng thường gặp (thiết kế, soạn mã, trình duyệt, văn phòng, dòng lệnh, trò chuyện…) đã có sẵn hồ sơ: cỡ dễ dùng và vai trò mặc định.
- **Giữ chỗ quen:** mỗi cửa sổ vào ô gần chỗ nó đang đứng, cửa sổ mới nhận ô còn trống. Bấm sắp xếp thêm lần nữa không làm cửa sổ đổi chỗ; muốn cửa sổ đang dùng vào ô đầu thì bấm `Win+Alt+X`.
- **Nhớ tỉ lệ chia:** kéo cạnh một cửa sổ đã xếp thì chỉ đường chia ở cạnh đó dịch theo. Tỉ lệ mới được nhớ theo nhóm ứng dụng và đi theo ứng dụng khi đổi ô. App cũng học cỡ tối thiểu của từng ứng dụng và chia ô quanh cỡ đó.
- **Đưa về giữa** (`Win+Alt+C`): cửa sổ quá to, quá nhỏ, đang phóng to hay lạc ra ngoài màn hình trở về dạng cửa sổ thường, nằm giữa màn hình và ở trên các cửa sổ khác. Cỡ đang vừa thì giữ nguyên; quá to hoặc quá nhỏ thì đổi về tối đa 75% diện tích màn hình (có thể chọn 60% hoặc 44%). Chế độ tự động để yên cửa sổ đó cho tới lần bạn bấm sắp xếp, khi đó nó vào ô như mọi cửa sổ khác. `Win+Alt+Z` trả cửa sổ về như cũ.
- **Tự cứu cửa sổ:** cửa sổ mới mở to hơn màn hình hoặc nằm ngoài màn hình được đưa về; cửa sổ bị khuất cũng vậy khi bạn mở lại hoặc chuyển sang nó. Sau khi cắm hay rút màn hình, cửa sổ bị bỏ lại bên ngoài cũng được đưa về.
- **Desktop ảo:** mỗi desktop giữ bố cục riêng, cửa sổ ở desktop khác không bao giờ bị di chuyển.
- **Dàn sang màn hình còn chỗ:** khi bấm sắp xếp mọi màn hình, cửa sổ lẽ ra phải dùng chung ô được chuyển sang màn hình còn trống. Cửa sổ bạn đang dùng thì không bị đổi màn hình.
- **Vai trò cửa sổ**, nhớ theo từng chương trình:
  - *Chính*: được ô lớn nhất.
  - *Bình thường*: chia chung vùng chính.
  - *Cột phụ*: vào cột hẹp bên cạnh, hoặc hàng dưới trên màn hình dọc. Mặc định cho các ứng dụng trò chuyện, nghe nhạc.
  - *Để yên*: không bao giờ bị sắp xếp.
- **Để yên một cửa sổ** (`Win+Alt+V`): riêng cửa sổ đó không bị sắp xếp nữa, tới khi nó đóng, ẩn xuống khay, app thoát hoặc bạn bấm lại. Trang Ứng dụng liệt kê mọi cửa sổ không được xếp kèm lý do.
- **Hoàn tác** (`Win+Alt+Z`): trả lại vị trí cửa sổ cùng tỉ lệ và kiểu chia trước lệnh gần nhất; bấm tiếp để lùi thêm, tối đa 20 bước.
- **Phím tắt đổi được:** đổi hoặc tắt từng phím trong cửa sổ Cài đặt.
- Không giành tiêu điểm: không kích hoạt cửa sổ nào, chỉ lệnh đưa về giữa mới đưa cửa sổ lên trên. Không bị treo khi một ứng dụng phản hồi chậm. Bù viền trong suốt của Windows 10/11 để khoảng cách giữa các ô thật sự đều nhau.

## Cài đặt

1. Tải `WindowArranger-<phiên bản>.exe` ở mục [Releases](../../releases). Exe chưa ký số nên SmartScreen có thể cảnh báo; khi đó chọn *More info → Run anyway*. Hoặc tự biên dịch từ mã nguồn.
2. Đặt tệp ở đâu cũng được, ví dụ `%LOCALAPPDATA%\Programs\WindowArranger\WindowArranger.exe`, rồi nhấp đúp. Biểu tượng sẽ hiện ở khay.
3. Tuỳ chọn: bật **Khởi động cùng Windows** ở trang Tổng quan của cửa sổ Cài đặt.

Đang dùng bản 1.0 thì thoát bản cũ ở khay trước, vì hai bản không chạy cùng lúc. Lần đầu chạy, bản mới tự lấy lại khoảng cách, chế độ tự động, ngôn ngữ và vai trò từ bản cũ.

## Phím tắt

| Phím | Tác dụng |
|---|---|
| `Win+Alt+A` | Sắp xếp màn hình đang dùng |
| `Win+Alt+S` | Sắp xếp mọi màn hình (dàn cửa sổ sang màn hình còn chỗ) |
| `Win+Alt+W` | Đổi lần lượt các kiểu chia; dừng ở kiểu nào thì nhớ kiểu đó |
| `Win+Alt+E` | Đặt lại tỉ lệ của màn hình đang dùng |
| `Win+Alt+C` | Đưa cửa sổ vừa dùng về giữa |
| `Win+Alt+X` | Đưa cửa sổ đang dùng lên ô đầu |
| `Win+Alt+V` | Để yên cửa sổ đang dùng, bấm lại thì xếp trở lại |
| `Win+Alt+Z` | Hoàn tác, bấm tiếp để lùi thêm |
| `Win+Alt+Q` | Bật/tắt chế độ tự động |

Đây là phím mặc định, đổi được ở trang **Phím tắt** của cửa sổ Cài đặt. Nếu ứng dụng khác đã chiếm một phím, Window Arranger sẽ báo và ghi rõ ở trang đó; menu khay và cửa sổ Cài đặt vẫn dùng bình thường.

## Cửa sổ Cài đặt và menu khay

Chạy lại exe khi app đang chạy, hoặc chọn *Cài đặt…* ở menu khay, để mở cửa sổ Cài đặt. Cửa sổ có 6 trang:

- **Tổng quan:** hình xem trước bố cục màn hình đang dùng, các nút sắp xếp, khoảng cách giữa cửa sổ (0 / 4 / 8 / 16 px), ngôn ngữ, khởi động cùng Windows.
- **Bố cục:** cách chia ô (theo ứng dụng, ô đều nhau, cố định), giữ chỗ quen, để yên tiện ích nhỏ, số cửa sổ xếp cạnh nhau, xoá những gì đã học, kèm hình xem trước.
- **Màn hình:** sơ đồ mọi màn hình kèm bố cục từng cái, desktop hiện tại, dàn sang màn hình còn chỗ, cỡ khi đưa về giữa, tự cứu cửa sổ.
- **Ứng dụng:** vai trò của từng chương trình; danh sách cửa sổ không được xếp và lý do.
- **Phím tắt:** đổi, tắt hoặc trả từng phím về mặc định.
- **Giới thiệu:** phiên bản, nơi lưu cài đặt và vài lưu ý.

Khi tắt chế độ tự động, đổi cài đặt bố cục thì các màn hình đã xếp và chưa bị xáo trộn đổi theo ngay; không thì app nhắc bấm sắp xếp.

Menu khay có các lệnh sắp xếp như bảng phím tắt, *Vai trò của &lt;chương trình&gt;* (áp dụng cho cửa sổ bạn vừa dùng), *Cài đặt…* và *Thoát*.

## Cách chọn bố cục

- Với mỗi màn hình, app dựng vài phương án chia (cột, hàng, ô chính kèm cột phụ, lưới…) và chấm điểm từng phương án theo cỡ mà mỗi ứng dụng cần. Ví dụ phần mềm thiết kế cần ô rộng, cửa sổ trò chuyện chỉ cần cột hẹp.
- Ứng dụng có vai trò *Cột phụ* nằm ở cột hẹp bên cạnh, hoặc hàng dưới trên màn hình dọc.
- Cửa sổ quá nhiều so với số ô tối đa (Tự động, 3, 4, 6, Tất cả) thì các cửa sổ dư dùng chung ô cuối.
- Khi bạn kéo cạnh, app tìm đúng đường chia ở cạnh đó và dịch nó. Tỉ lệ được lưu theo nhóm ứng dụng đang mở, nên lần sau mở lại đúng bộ ứng dụng ấy thì bố cục cũ trở lại.

## Dòng lệnh

```
WindowArranger.exe                 chạy ở khay (chỉ một bản); đang chạy thì mở Cài đặt
WindowArranger.exe --settings      mở cửa sổ Cài đặt của bản đang chạy
WindowArranger.exe --now           xếp màn hình đang dùng một lần
WindowArranger.exe --all           xếp mọi màn hình một lần
WindowArranger.exe --dry [--all]   in kế hoạch (cửa sổ, vai trò, khung hiện tại và khung đích), không di chuyển gì
WindowArranger.exe --quit          thoát bản đang chạy
WindowArranger.exe --lang=en|vi    ép ngôn ngữ cho lần chạy này
WindowArranger.exe --demo          mở cửa sổ Cài đặt với dữ liệu mẫu
```

## Nơi lưu cài đặt

- **Cài đặt:** `%APPDATA%\SapXepCuaSo\config.ini`, là tệp văn bản thường, gồm các lựa chọn, phím tắt đã đổi, vai trò theo chương trình, tỉ lệ đã học và cỡ tối thiểu đã học.
- **Khởi động cùng Windows:** giá trị `SapXepCuaSo` trong `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Bản 1.0 lưu cài đặt ở `HKCU\Software\SapXepCuaSo`. Từ bản 1.1, app chỉ đọc khoá này một lần và không xoá nó.

## Biên dịch từ mã nguồn

Cần [Rust](https://rustup.rs) (bản stable, MSVC).

```powershell
git clone https://github.com/gabeohp91/window-arranger
cd window-arranger
cargo test --workspace   # chạy kiểm thử
.\build.cmd              # -> WindowArranger.exe
```

Mã gồm hai crate:
- `layout`: phần tính bố cục, thuần Rust, không gọi Windows, có kiểm thử.
- `app`: phần gọi Windows, gồm khay, phím tắt, móc sự kiện, desktop ảo và cửa sổ Cài đặt.

## Gỡ cài đặt

1. Cửa sổ Cài đặt → tắt *Khởi động cùng Windows*, rồi menu khay → *Thoát*.
2. Xoá tệp `WindowArranger.exe`.
3. Tuỳ chọn: xoá thư mục `%APPDATA%\SapXepCuaSo` và khoá `HKCU\Software\SapXepCuaSo`.

## Giới hạn

- Chỉ chạy trên Windows 10/11 64-bit.
- Không chuyển được cửa sổ sang desktop ảo khác, vì Windows chỉ cho phép chương trình chuyển cửa sổ của chính nó.
- App chạy quyền thường không di chuyển được cửa sổ chạy quyền quản trị. Nếu cần, hãy chạy Window Arranger bằng quyền quản trị.
- Cửa sổ công cụ, cửa sổ luôn ở trên, hộp thoại và cửa sổ không đổi được kích thước không được xếp vào ô. Lệnh đưa về giữa vẫn dùng được cho cửa sổ không đổi được kích thước và hộp thoại có thanh tiêu đề.

## Giấy phép

[MIT](LICENSE) © Nguyễn Duy Tùng ([duytung.vn](https://duytung.vn))

---

# English

[Tiếng Việt](#window-arranger) · **English**

An automatic **window tiler for Windows 10/11** that sits in the system tray. It keeps the windows of every monitor neatly arranged side by side: open, close, minimize or move a window and the screen re-tiles itself. It knows how much room each kind of app needs, remembers the splits you drag, and brings back windows that are too big, too small or lost off-screen.

- One exe of about 930 KB, written in Rust on plain Win32: no runtime, no installer, no admin rights, no hooks injected into other apps.
- Multi-monitor and mixed-DPI aware, landscape, portrait and ultra-wide screens, and Windows virtual desktops (Desktop 1, 2, 3…).
- A self-drawn settings window, light and dark following Windows, English and Vietnamese.
- Version 1.3.0 · MIT License.

## Contents

- [Features](#features)
- [Install](#install)
- [Hotkeys](#hotkeys)
- [Settings window and tray menu](#settings-window-and-tray-menu)
- [How the layout is chosen](#how-the-layout-is-chosen)
- [Command line](#command-line)
- [Settings storage](#settings-storage)
- [Build from source](#build-from-source)
- [Uninstall](#uninstall)
- [Limitations](#limitations)
- [License](#license)

## Features

- **Auto mode:** a monitor is re-tiled whenever its set of windows changes. Full-screen apps (games, videos) are never disturbed.
- **Layout chosen by scoring:** several shapes (columns, rows, main area plus column, main area plus row, grid) are tried and the one that best fits the open apps wins. About 95 common apps (design, coding, browsers, office, terminals, chat…) come with a profile: a comfortable size and a default role.
- **Windows keep their place:** each window takes the cell nearest to where it is; a new window takes the free cell. Arranging again does not move anything; press `Win+Alt+X` to give the window in use the first cell.
- **Learns your splits:** drag the edge of a tiled window and only the divider on that edge moves. The ratio is remembered for that group of apps and follows each app when cells swap. Each app's minimum size is learned too, and the layout works around it.
- **Bring to the middle** (`Win+Alt+C`): a window that is too big, too small, maximized or lost off-screen goes back to a normal window, centred and above the others. A handy size is kept; one too big or too small is changed to at most 75% of the screen area (or 60%, 44%). Auto mode leaves the window alone until you press arrange, which tiles it like any other window. `Win+Alt+Z` puts the window back.
- **Self-rescue:** new windows that open bigger than the screen or outside it are brought back, and so are windows out of sight when you restore or switch to them. After monitors are plugged in or out, windows left off-screen are brought back too.
- **Virtual desktops:** each desktop keeps its own layout; windows on other desktops are never moved.
- **Spread to monitors with room:** arranging every monitor moves windows that would have to share a cell to a monitor with free space. The window you are using never changes monitor.
- **Window roles**, remembered per program:
  - *Main*: gets the biggest cell.
  - *Normal*: shares the main area.
  - *Side column*: goes into a narrow column, or a bottom row on portrait screens. This is the default for chat and music apps.
  - *Leave alone*: never arranged.
- **Leave one window alone** (`Win+Alt+V`): that window is no longer arranged until it closes or hides to the tray, the app exits or you press the keys again. The Apps page lists every window that is not arranged, with the reason.
- **Undo** (`Win+Alt+Z`): puts back the windows together with the ratios and layout from before the last command; press again to go further back, up to 20 steps.
- **Your own shortcuts:** change or switch off each one in the settings window.
- No focus stealing: windows are never activated, and only bring to the middle raises one. Never blocks when an app is slow to respond. Compensates the invisible borders of Windows 10/11 windows so gaps are truly even.

## Install

1. Download `WindowArranger-<version>.exe` from [Releases](../../releases). It is not code-signed, so SmartScreen may warn: *More info → Run anyway*. Or build it yourself.
2. Put it anywhere, e.g. `%LOCALAPPDATA%\Programs\WindowArranger\WindowArranger.exe`, and double-click it. An icon appears in the tray.
3. Optional: turn on **Start with Windows** on the Overview page of the settings window.

If version 1.0 is running, exit it from the tray first: the two versions cannot run at the same time. On its first run the new version takes over the gap, auto mode, language and roles from 1.0.

## Hotkeys

| Keys | Action |
|---|---|
| `Win+Alt+A` | Arrange the current monitor |
| `Win+Alt+S` | Arrange every monitor (spreading windows to monitors with room) |
| `Win+Alt+W` | Cycle through layouts; the one you stop at is remembered |
| `Win+Alt+E` | Reset the ratios of the current monitor |
| `Win+Alt+C` | Bring the last used window to the middle |
| `Win+Alt+X` | Move the window in use to the first cell |
| `Win+Alt+V` | Leave the window in use alone; press again to arrange it again |
| `Win+Alt+Z` | Undo; press again to go further back |
| `Win+Alt+Q` | Toggle auto mode |

These are the defaults; change them on the **Shortcuts** page of the settings window. If another app already owns a hotkey, Window Arranger tells you and marks it on that page; the tray menu and the settings window still work.

## Settings window and tray menu

Run the exe again while it is running, or choose *Settings…* in the tray menu. The settings window has 6 pages:

- **Overview:** live preview of the current monitor, arrange buttons, gap between windows (0 / 4 / 8 / 16 px), language, start with Windows.
- **Layout:** how to split the screen (by app, even cells, fixed), keep places, leave small tools alone, most tiles, forget what was learned, with a preview.
- **Displays:** a map of every monitor with its layout, the current desktop, spreading, the bring-back size, self-rescue.
- **Apps:** the role of each program; the windows that are not arranged and why.
- **Shortcuts:** change, switch off or reset each hotkey.
- **About:** version, settings file and a few notes.

With auto mode off, layout settings apply at once to monitors that are still arranged; otherwise the app reminds you to press arrange.

The tray menu has the same arrange commands as the hotkeys, *Role of &lt;program&gt;* (for the window you used last), *Settings…* and *Exit*.

## How the layout is chosen

- For each monitor, several candidate shapes are built (columns, rows, main area with side column, grid…) and scored against the size each app needs. For example, a design app needs a wide cell and a chat window only a narrow column.
- *Side column* apps go into a narrow column, or a bottom row on portrait screens.
- When there are more windows than the most tiles setting (auto, 3, 4, 6, all), the extra windows share the last cell.
- When you drag an edge, the divider on that edge is found and moved. The ratio is stored for the group of open apps, so the same layout comes back the next time you open the same apps.

## Command line

```
WindowArranger.exe                 start in the tray (single instance); if running, open Settings
WindowArranger.exe --settings      open the settings window of the running copy
WindowArranger.exe --now           arrange the current monitor once
WindowArranger.exe --all           arrange every monitor once
WindowArranger.exe --dry [--all]   print the plan (window, role, current and target rectangles), move nothing
WindowArranger.exe --quit          exit the running copy
WindowArranger.exe --lang=en|vi    override the language for this run
WindowArranger.exe --demo          open the settings window with sample data
```

## Settings storage

- **Settings:** `%APPDATA%\SapXepCuaSo\config.ini`, a plain text file with your choices, changed hotkeys, roles per program, learned ratios and learned minimum sizes.
- **Start with Windows:** the value `SapXepCuaSo` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Version 1.0 kept its settings in `HKCU\Software\SapXepCuaSo`. Later versions read that key once and never delete it.

## Build from source

Needs [Rust](https://rustup.rs) (stable, MSVC).

```powershell
git clone https://github.com/gabeohp91/window-arranger
cd window-arranger
cargo test --workspace   # run the tests
.\build.cmd              # -> WindowArranger.exe
```

The code has two crates:
- `layout`: the layout maths, plain Rust with no Windows calls, with tests.
- `app`: everything that talks to Windows: tray, hotkeys, event hooks, virtual desktops and the settings window.

## Uninstall

1. Settings window → turn off *Start with Windows*, then tray menu → *Exit*.
2. Delete `WindowArranger.exe`.
3. Optional: delete the folder `%APPDATA%\SapXepCuaSo` and the key `HKCU\Software\SapXepCuaSo`.

## Limitations

- Windows 10/11 64-bit only.
- Windows cannot be moved to another virtual desktop: Windows only lets a program move its own windows there.
- A normal-rights app cannot move elevated (administrator) windows. Run Window Arranger elevated if you need that.
- Tool windows, always-on-top windows, dialogs and windows that cannot be resized are not tiled. Bring to the middle still works on fixed-size windows and on dialogs with a title bar.

## License

[MIT](LICENSE) © Nguyễn Duy Tùng ([duytung.vn](https://duytung.vn))
