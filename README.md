# Window Arranger

**English** · [Tiếng Việt](#tiếng-việt)

A tiny automatic **window tiler for Windows 10/11**. It sits in the system tray and keeps the windows of every monitor neatly arranged side by side: open, close, minimize or move a window and the screen re-tiles itself. Drag a window edge to resize a split and Window Arranger remembers the ratio; drag a window onto another one to swap them.

- One 45 KB exe, written in plain C# and compiled with the `csc.exe` that ships with Windows: no runtime, no installer, no admin rights, no hooks injected into other apps.
- Multi-monitor and mixed-DPI aware, landscape and portrait screens, ultra-wide screens.
- Bilingual: English and Vietnamese, following the Windows display language, switchable from the tray menu.
- Version 1.0.0 · MIT License.

## Contents

- [Features](#features)
- [Install](#install)
- [Hotkeys](#hotkeys)
- [Tray menu](#tray-menu)
- [How the layout works](#how-the-layout-works)
- [Command line](#command-line)
- [Settings storage](#settings-storage)
- [Build from source](#build-from-source)
- [Uninstall](#uninstall)
- [Limitations](#limitations)
- [License](#license)

## Features

- **Auto mode** (on by default): a monitor is re-tiled whenever its set of windows changes: a window opens, closes, is minimized, maximized, restored, moved to another monitor (also `Win+Shift+Arrow`), or a virtual desktop is switched. Full-screen apps (games, videos) are never disturbed.
- **Learns your splits**: drag the edge of a tiled window and only the divider on that edge moves; the neighbouring cell shrinks or grows, the rest stays. The new ratio is remembered for that layout.
- **Swap by dragging**: drop a window on another cell to swap places; drop it on another monitor to insert it under the cursor.
- **Window roles**, remembered per program:
  - *Main*: gets the biggest cell (default for AutoCAD, Blender, CapCut, Photoshop, Illustrator, Revit, SketchUp, Premiere, After Effects, Visual Studio).
  - *Normal*: shares the main area.
  - *Side*: goes into a narrow column on the right, or a bottom row on portrait screens (default for Zalo, Telegram, Discord, Slack, Teams, Spotify, WhatsApp, Signal, Messenger, Skype, Viber, LINE).
  - *Don't arrange*: left completely free.
- **Undo** the last arrangement, **re-split evenly**, adjustable **gap** (0 / 4 / 8 / 16 px).
- Compensates the invisible borders of Windows 10/11 windows, so gaps are truly even.
- Never activates or reorders windows (no focus stealing), never blocks if an app is slow to respond.

## Install

1. Download `WindowArranger.exe` from [Releases](../../releases) (not code-signed; SmartScreen may warn: *More info → Run anyway*), or build it yourself.
2. Put it anywhere, e.g. `%LOCALAPPDATA%\Programs\WindowArranger\WindowArranger.exe`, and double-click it. A blue icon appears in the tray.
3. Optional: tray menu → **Start with Windows**.

## Hotkeys

| Keys | Action |
|---|---|
| `Win+Alt+A` | Arrange the current monitor |
| `Win+Alt+S` | Arrange every monitor |
| `Win+Alt+Z` | Undo the last arrangement |
| `Win+Alt+Q` | Toggle auto mode |
| `Win+Alt+E` | Re-split the current monitor evenly (keeps the side column width) |

Left-click on the tray icon = arrange the current monitor. If another app already owns a hotkey, Window Arranger tells you and the tray menu still works.

## Tray menu

*Arrange current monitor* · *Arrange every monitor* · *Undo* · *Auto arrange* · *Role of &lt;program&gt;* (Main / Normal / Side / Don't arrange / Default) · *Gap between windows* · *Re-split this monitor evenly* · *Forget all learned ratios* · *Language / Ngôn ngữ* (Auto / English / Tiếng Việt) · *Start with Windows* · *Exit*.

The role menu applies to the window you used last.

## How the layout works

Each monitor's layout is a small tree: every node splits its area into cells side by side or stacked, with its own ratios.

- 1 main window: full work area. 2: side by side (stacked on portrait screens). 3: one big cell plus two stacked (three columns on ultra-wide screens). 4 or more: a grid whose row count keeps cells closest to a 1.4 aspect ratio, upper rows getting fewer, wider cells.
- Side apps take a column of about 24 % on landscape screens (30 % row on portrait).
- When you drag an edge, Window Arranger finds exactly the divider on that edge in the tree, moves it (each cell keeps at least 10 %), and stores the ratio under a key such as `L:m3` (landscape, three main windows), so the same layout comes back next time.

## Command line

```
WindowArranger.exe                 start in the tray (single instance)
WindowArranger.exe --now           arrange the current monitor once and exit
WindowArranger.exe --all           arrange every monitor once and exit
WindowArranger.exe --dry [--all]   print the plan (window, role, current and target rectangles) without moving anything
WindowArranger.exe --lang=en|vi    override the language for this run
```

## Settings storage

Everything is in `HKCU\Software\SapXepCuaSo`: `Gap`, `Auto`, `Language`, sub-keys `Roles` (per program) and `Weights` (learned ratios). Start-with-Windows uses the value `SapXepCuaSo` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Nothing is written anywhere else.

## Build from source

```powershell
git clone https://github.com/gabeohp91/window-arranger
cd window-arranger
.\build.cmd        # -> WindowArranger.exe
```

## Uninstall

Tray menu → untick *Start with Windows* → *Exit*, delete `WindowArranger.exe`, and optionally delete the key `HKCU\Software\SapXepCuaSo`.

## Limitations

- Windows only (10/11, .NET Framework 4.x).
- Windows that cannot be resized, tool windows, always-on-top windows and dialogs are left alone.
- Elevated (administrator) windows cannot be moved by a normal-rights app; run Window Arranger elevated if you need that.

## License

[MIT](LICENSE) © Nguyễn Duy Tùng ([duytung.vn](https://duytung.vn))

---

# Tiếng Việt

[English](#window-arranger) · **Tiếng Việt**

Trình **tự động sắp xếp cửa sổ cho Windows 10/11**, rất nhỏ gọn. App nằm ở khay hệ thống và giữ cửa sổ trên mọi màn hình luôn xếp gọn cạnh nhau: mở, đóng, thu nhỏ hay chuyển một cửa sổ là màn hình tự xếp lại. Kéo cạnh cửa sổ để đổi tỉ lệ chia, Window Arranger sẽ nhớ tỉ lệ đó; kéo một cửa sổ thả vào ô khác để đổi chỗ.

- Một tệp exe 45 KB, viết bằng C# thuần, biên dịch bằng `csc.exe` có sẵn trong Windows: không cần runtime, bộ cài hay quyền quản trị, không chèn mã vào ứng dụng khác.
- Hỗ trợ nhiều màn hình với độ phóng khác nhau, màn hình ngang, dọc và siêu rộng.
- Song ngữ Anh – Việt, mặc định theo ngôn ngữ hiển thị của Windows, đổi được trong menu khay.
- Phiên bản 1.0.0 · Giấy phép MIT.

## Mục lục

- [Tính năng](#tính-năng)
- [Cài đặt](#cài-đặt)
- [Phím tắt](#phím-tắt)
- [Menu khay](#menu-khay)
- [Cách bố cục hoạt động](#cách-bố-cục-hoạt-động)
- [Dòng lệnh](#dòng-lệnh)
- [Nơi lưu cài đặt](#nơi-lưu-cài-đặt)
- [Biên dịch từ mã nguồn](#biên-dịch-từ-mã-nguồn)
- [Gỡ cài đặt](#gỡ-cài-đặt)
- [Giới hạn](#giới-hạn)
- [Giấy phép](#giấy-phép)

## Tính năng

- **Chế độ tự động** (bật sẵn): một màn hình được xếp lại khi tập cửa sổ trên đó thay đổi. Các trường hợp gồm:
  - cửa sổ mở, đóng, thu nhỏ, phóng to hoặc khôi phục,
  - cửa sổ chuyển sang màn hình khác (kể cả bằng `Win+Shift+mũi tên`),
  - chuyển desktop ảo.

  App toàn màn hình (game, video) không bao giờ bị động vào.
- **Nhớ tỉ lệ chia:** kéo cạnh một cửa sổ đã xếp thì chỉ đường chia ở cạnh đó dịch theo. Ô bên cạnh co lại hoặc giãn ra, các ô khác giữ nguyên. Tỉ lệ mới được nhớ cho bố cục đó.
- **Đổi chỗ bằng cách kéo:** thả cửa sổ vào ô khác để đổi chỗ; thả sang màn hình khác thì cửa sổ được chèn vào ô dưới con trỏ.
- **Vai trò cửa sổ**, nhớ theo từng chương trình:
  - *Chính*: được ô lớn nhất. Mặc định cho AutoCAD, Blender, CapCut, Photoshop, Illustrator, Revit, SketchUp, Premiere, After Effects, Visual Studio.
  - *Bình thường*: chia chung vùng chính.
  - *Phụ*: vào cột hẹp bên phải, hoặc hàng dưới trên màn hình dọc. Mặc định cho Zalo, Telegram, Discord, Slack, Teams, Spotify, WhatsApp, Signal, Messenger, Skype, Viber, LINE.
  - *Không sắp xếp*: để hoàn toàn tự do.
- **Hoàn tác** lần xếp gần nhất, **chia đều lại**, chỉnh **khoảng cách** giữa cửa sổ (0 / 4 / 8 / 16 px).
- Bù viền trong suốt của cửa sổ Windows 10/11 để khoảng cách giữa các ô đều thật sự.
- Không kích hoạt hay đổi thứ tự chồng của cửa sổ (không giành tiêu điểm), không bị treo khi một ứng dụng phản hồi chậm.

## Cài đặt

1. Tải `WindowArranger.exe` ở mục [Releases](../../releases). Exe chưa ký số nên SmartScreen có thể cảnh báo: chọn *More info → Run anyway*. Hoặc tự biên dịch.
2. Đặt tệp ở đâu cũng được, ví dụ `%LOCALAPPDATA%\Programs\WindowArranger\WindowArranger.exe`, rồi nhấp đúp. Biểu tượng xanh sẽ hiện ở khay.
3. Tuỳ chọn: menu khay → **Khởi động cùng Windows**.

## Phím tắt

| Phím | Tác dụng |
|---|---|
| `Win+Alt+A` | Sắp xếp màn hình đang dùng |
| `Win+Alt+S` | Sắp xếp từng màn hình |
| `Win+Alt+Z` | Hoàn tác lần xếp gần nhất |
| `Win+Alt+Q` | Bật/tắt chế độ tự động |
| `Win+Alt+E` | Chia đều lại màn hình đang dùng (giữ độ rộng cột phụ) |

Nhấp chuột trái vào biểu tượng khay cũng sắp xếp màn hình đang dùng. Nếu ứng dụng khác đã chiếm một phím tắt, Window Arranger sẽ báo, và menu khay vẫn dùng được bình thường.

## Menu khay

*Sắp xếp màn hình đang dùng* · *Sắp xếp từng màn hình* · *Hoàn tác* · *Tự động sắp xếp* · *Vai trò của &lt;chương trình&gt;* (Chính / Bình thường / Phụ / Không sắp xếp / Theo mặc định) · *Khoảng cách giữa cửa sổ* · *Chia đều lại màn hình này* · *Xoá mọi tỉ lệ đã học* · *Language / Ngôn ngữ* (Tự động / English / Tiếng Việt) · *Khởi động cùng Windows* · *Thoát*.

Menu vai trò áp dụng cho cửa sổ bạn vừa dùng.

## Cách bố cục hoạt động

Bố cục của mỗi màn hình là một cây nhỏ: mỗi nút chia vùng của nó thành các ô cạnh nhau hoặc chồng nhau, theo tỉ lệ riêng.

- **Số cửa sổ chính:**
  - 1 cửa sổ: chiếm cả vùng làm việc.
  - 2 cửa sổ: cạnh nhau (chồng nhau trên màn hình dọc).
  - 3 cửa sổ: một ô lớn cộng hai ô chồng nhau (ba cột trên màn hình siêu rộng).
  - Từ 4 cửa sổ: thành lưới. Số hàng được chọn sao cho ô gần tỷ lệ 1,4 nhất; hàng trên ít cửa sổ hơn nên ô rộng hơn.
- **Ứng dụng phụ:** chiếm cột khoảng 24 % trên màn hình ngang, hàng 30 % trên màn hình dọc.
- **Khi bạn kéo cạnh:** Window Arranger tìm đúng đường chia ở cạnh đó trong cây và dịch nó, mỗi ô giữ tối thiểu 10 %. Tỉ lệ được lưu dưới một khoá như `L:m3` (màn hình ngang, ba cửa sổ chính), nên lần sau bố cục cũ trở lại đúng như vậy.

## Dòng lệnh

```
WindowArranger.exe                 chạy ở khay (chỉ một bản)
WindowArranger.exe --now           xếp màn hình đang dùng một lần rồi thoát
WindowArranger.exe --all           xếp mọi màn hình một lần rồi thoát
WindowArranger.exe --dry [--all]   in kế hoạch (cửa sổ, vai trò, khung hiện tại và khung đích), không di chuyển gì
WindowArranger.exe --lang=en|vi    ép ngôn ngữ cho lần chạy này
```

## Nơi lưu cài đặt

- **Cài đặt chính:** nằm trong `HKCU\Software\SapXepCuaSo`, gồm `Gap`, `Auto`, `Language`, và hai khoá con:
  - `Roles`: vai trò theo từng chương trình,
  - `Weights`: các tỉ lệ đã học.
- **Khởi động cùng Windows:** dùng giá trị `SapXepCuaSo` trong `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

Ngoài hai chỗ trên, app không ghi gì ở nơi khác.

## Biên dịch từ mã nguồn

```powershell
git clone https://github.com/gabeohp91/window-arranger
cd window-arranger
.\build.cmd        # -> WindowArranger.exe
```

## Gỡ cài đặt

1. Menu khay → bỏ dấu *Khởi động cùng Windows* → *Thoát*.
2. Xoá tệp `WindowArranger.exe`.
3. Tuỳ chọn: xoá khoá `HKCU\Software\SapXepCuaSo`.

## Giới hạn

- Chỉ chạy trên Windows 10/11 có .NET Framework 4.x.
- Không động vào cửa sổ không đổi được kích thước, cửa sổ công cụ, cửa sổ luôn ở trên và hộp thoại.
- App chạy quyền thường không di chuyển được cửa sổ chạy quyền quản trị; nếu cần, hãy chạy Window Arranger bằng quyền quản trị.

## Giấy phép

[MIT](LICENSE) © Nguyễn Duy Tùng ([duytung.vn](https://duytung.vn))
