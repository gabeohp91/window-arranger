// SapXep (Window Arranger) - automatically tiles the open windows on each monitor.
// SapXep (Sắp xếp cửa sổ) - tự động sắp xếp các cửa sổ đang mở trên từng màn hình.
//
// Build: build.cmd (uses the csc.exe that ships with Windows, nothing to install).
// Biên dịch: build.cmd (dùng csc.exe có sẵn trong Windows, không cần cài gì thêm).
//
// Run without arguments: lives in the system tray.
// Chạy không tham số: nằm ở khay hệ thống.
//   Win+Alt+A  arrange the current monitor          / sắp xếp màn hình đang dùng
//   Win+Alt+S  arrange every monitor                / sắp xếp từng màn hình
//   Win+Alt+Z  undo                                 / hoàn tác
//   Win+Alt+Q  toggle auto mode                     / bật/tắt chế độ tự động
//   Win+Alt+E  re-split the current monitor evenly  / chia đều lại màn hình đang dùng
//              (keeps the side-app column width)    / (giữ độ rộng cột ứng dụng phụ)
//
// Auto mode: re-tiles a monitor whenever its set of windows changes (open, close, minimize,
// maximize, restore, move to another monitor, switch virtual desktop). Drag a window onto
// another cell = swap; drag a window edge = move exactly that divider (only the neighbour on
// the other side grows/shrinks); ratios are remembered per layout.
// Chế độ tự động: xếp lại một màn hình khi tập cửa sổ trên đó thay đổi (mở, đóng, thu nhỏ,
// phóng to, khôi phục, chuyển màn hình, chuyển desktop ảo). Kéo cửa sổ vào ô khác = đổi chỗ;
// kéo cạnh cửa sổ = dịch đúng đường chia đó (chỉ ô bên kia co lại), nhớ tỉ lệ theo từng bố cục.
//
// Window roles (main / normal / side / ignore) are remembered per process name.
// Vai trò ứng dụng (chính / bình thường / phụ / bỏ qua) nhớ theo tên tiến trình.
//
// Arguments: --now (arrange once and exit), --all, --dry (print the plan only, move nothing),
//            --lang=en | --lang=vi (override the UI language for this run).
// Tham số: --now (xếp một lần rồi thoát), --all, --dry (chỉ in kế hoạch, không di chuyển),
//          --lang=en | --lang=vi (ép ngôn ngữ giao diện cho lần chạy này).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

using System.Reflection;

// File properties shown in Windows Explorer. / Thông tin tệp hiện trong File Explorer.
[assembly: AssemblyTitle("SapXep Window Arranger")]
[assembly: AssemblyDescription("Automatic window tiling / Tự động sắp xếp cửa sổ")]
[assembly: AssemblyProduct("SapXep Window Arranger")]
[assembly: AssemblyCompany("Nguyễn Duy Tùng (duytung.vn)")]
[assembly: AssemblyCopyright("(©) Nguyễn Duy Tùng — duytung.vn. MIT License.")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]
[assembly: AssemblyInformationalVersion("1.0.0")]
static class W
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags; }
    [StructLayout(LayoutKind.Sequential)] public struct WINDOWPLACEMENT { public int length, flags, showCmd; public POINT ptMin, ptMax; public RECT rcNormal; }
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    public delegate void WinEventProc(IntPtr hook, uint ev, IntPtr h, int idObject, int idChild, uint thread, uint time);

    [DllImport("user32")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] public static extern int GetWindowTextLength(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern IntPtr GetAncestor(IntPtr h, uint flags);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
    [DllImport("user32")] public static extern IntPtr MonitorFromPoint(POINT p, uint f);
    [DllImport("user32")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool GetMonitorInfo(IntPtr m, ref MONITORINFO mi);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
    [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32")] public static extern bool GetWindowPlacement(IntPtr h, ref WINDOWPLACEMENT wp);
    [DllImport("user32")] public static extern bool SetWindowPlacement(IntPtr h, ref WINDOWPLACEMENT wp);
    [DllImport("user32")] public static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
    [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
    [DllImport("user32")] public static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr mod, WinEventProc f, uint pid, uint tid, uint flags);
    [DllImport("user32")] public static extern bool UnhookWinEvent(IntPtr h);
    [DllImport("user32")] public static extern short GetAsyncKeyState(int vk);
    [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int size);
    [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);
}

// Compute in real pixels of each monitor (works even when monitors use different scaling).
// Tính toán bằng pixel thật của từng màn hình (đúng cả khi các màn hình có độ phóng khác nhau).
sealed class DpiScope : IDisposable
{
    readonly IntPtr old;
    public DpiScope() { old = W.SetThreadDpiAwarenessContext(new IntPtr(-4)); }
    public void Dispose() { W.SetThreadDpiAwarenessContext(old); }
}

// UI language: "auto" follows the Windows display language (Vietnamese -> vi, anything else -> en).
// Ngôn ngữ giao diện: "auto" theo ngôn ngữ hiển thị của Windows (tiếng Việt -> vi, còn lại -> en).
static class L
{
    public static string Choice = "auto";   // auto | en | vi
    public static bool Vi
    {
        get { return Choice == "vi" || (Choice == "auto" && CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "vi"); }
    }
    public static string T(string en, string vi) { return Vi ? vi : en; }
}

enum Role { Main, Normal, Side, Float }

class Win
{
    public IntPtr H, Mon;
    public string Title, Cls, Proc;
    public Role Role;
    public bool Parked;      // minimized / maximized / on another virtual desktop: keep its slot, don't tile / thu nhỏ, phóng to hoặc ở desktop ảo khác: giữ chỗ, không xếp
    public Rectangle Frame;  // visible frame (without the invisible border) / khung nhìn thấy (bỏ viền trong suốt)
}

// A layout is a tree: each node splits its area into side-by-side (horizontal) or stacked (vertical)
// cells with its own ratios (Key). Dragging a window edge changes the ratio of exactly that divider.
// Bố cục là một cây: mỗi nút chia vùng của nó thành các ô cạnh nhau (ngang) hoặc chồng nhau (dọc)
// theo tỉ lệ riêng (Key). Kéo cạnh cửa sổ = đổi tỉ lệ của đúng đường chia đó.
class Node
{
    public Win Leaf;
    public bool Side;          // true: children side by side horizontally; false: stacked vertically / true: con xếp cạnh nhau theo chiều ngang; false: chồng theo chiều dọc
    public string Key;         // name used to remember ratios, e.g. "L:m3" = landscape, 3 main windows / tên để nhớ tỉ lệ, vd "L:m3" = màn hình ngang, 3 cửa sổ chính
    public double[] Def;       // default ratios (null = equal split) / tỉ lệ mặc định (null = chia đều)
    public readonly List<Node> Kids = new List<Node>();
    public Rectangle Rect;
    public static Node L(Win w) { return new Node { Leaf = w }; }
    public static Node S(bool side, string key, IEnumerable<Node> kids, double[] def)
    {
        var n = new Node { Side = side, Key = key, Def = def };
        n.Kids.AddRange(kids);
        return n.Kids.Count == 1 ? n.Kids[0] : n;
    }
}

static class Settings
{
    const string Key = @"Software\SapXepCuaSo";
    public static int Gap = 8;
    public static bool Auto = true;
    static readonly Dictionary<string, Role> roles = new Dictionary<string, Role>(StringComparer.OrdinalIgnoreCase);
    static readonly Dictionary<string, double[]> weights = new Dictionary<string, double[]>();   // learned ratio of each divider / tỉ lệ đã học của từng đường chia
    static readonly string[] SideApps = { "zalo", "telegram", "discord", "slack", "ms-teams", "teams", "spotify", "whatsapp", "signal", "messenger", "skype", "viber", "line" };
    static readonly string[] MainApps = { "acad", "blender", "capcut", "photoshop", "illustrator", "revit", "sketchup", "adobe premiere pro", "afterfx", "devenv" };

    public static void Load()
    {
        using (var k = Registry.CurrentUser.OpenSubKey(Key))
            if (k != null)
            {
                Gap = Convert.ToInt32(k.GetValue("Gap", 8));
                Auto = Convert.ToInt32(k.GetValue("Auto", 1)) != 0;
                string lang = Convert.ToString(k.GetValue("Language", "auto"));
                L.Choice = lang == "en" || lang == "vi" ? lang : "auto";
            }
        using (var k = Registry.CurrentUser.OpenSubKey(Key + @"\Roles"))
            if (k != null)
                foreach (string n in k.GetValueNames()) { Role r; if (Enum.TryParse(Convert.ToString(k.GetValue(n)), out r)) roles[n] = r; }
        using (var k = Registry.CurrentUser.OpenSubKey(Key + @"\Weights"))
            if (k != null)
                foreach (string n in k.GetValueNames())
                    try { weights[n] = Convert.ToString(k.GetValue(n)).Split(',').Select(x => double.Parse(x, CultureInfo.InvariantCulture)).ToArray(); }
                    catch { }
    }

    public static void Save()
    {
        using (var k = Registry.CurrentUser.CreateSubKey(Key))
        {
            k.SetValue("Gap", Gap);
            k.SetValue("Auto", Auto ? 1 : 0);
            k.SetValue("Language", L.Choice);
        }
    }

    // Ratios of the k cells along one divider (sum = 1). Not learned yet: use the default / equal split.
    // Tỉ lệ của k ô trong một đường chia (tổng = 1). Chưa học thì dùng mặc định / chia đều.
    public static double[] Weights(string key, int k, double[] def)
    {
        double[] w;
        if (!weights.TryGetValue(key, out w) || w.Length != k) w = def != null && def.Length == k ? def : Enumerable.Repeat(1.0, k).ToArray();
        double s = w.Sum();
        return w.Select(x => x / s).ToArray();
    }
    public static void SetWeights(string key, double[] w)
    {
        weights[key] = w;
        using (var k = Registry.CurrentUser.CreateSubKey(Key + @"\Weights"))
            k.SetValue(key, string.Join(",", w.Select(x => x.ToString("0.####", CultureInfo.InvariantCulture))));
    }
    public static void ClearWeights(IEnumerable<string> keys)   // null = clear all / null = xoá hết
    {
        using (var k = Registry.CurrentUser.CreateSubKey(Key + @"\Weights"))
            foreach (var key in (keys ?? weights.Keys).ToList()) { weights.Remove(key); k.DeleteValue(key, false); }
    }

    public static Role DefaultRole(string proc)
    {
        string p = proc.ToLowerInvariant();
        if (SideApps.Contains(p)) return Role.Side;
        if (MainApps.Contains(p)) return Role.Main;
        return Role.Normal;
    }
    public static Role RoleOf(string proc) { Role r; return roles.TryGetValue(proc, out r) ? r : DefaultRole(proc); }
    public static bool HasOverride(string proc) { return roles.ContainsKey(proc); }
    public static void SetRole(string proc, Role? r)
    {
        using (var k = Registry.CurrentUser.CreateSubKey(Key + @"\Roles"))
        {
            if (r.HasValue) { roles[proc] = r.Value; k.SetValue(proc, r.Value.ToString()); }
            else { roles.Remove(proc); k.DeleteValue(proc, false); }
        }
    }
}

static class Arranger
{
    public static IntPtr LastFg;
    static readonly uint Self = (uint)Process.GetCurrentProcess().Id;
    static readonly Dictionary<IntPtr, List<IntPtr>> order = new Dictionary<IntPtr, List<IntPtr>>();   // cell order per monitor / thứ tự ô theo từng màn hình
    static readonly Dictionary<IntPtr, string> sigs = new Dictionary<IntPtr, string>();                // window set tiled last time / tập cửa sổ đã xếp lần trước
    static readonly Dictionary<IntPtr, Rectangle> targets = new Dictionary<IntPtr, Rectangle>();
    static readonly Dictionary<IntPtr, Node> trees = new Dictionary<IntPtr, Node>();   // most recent layout of each monitor / bố cục lần xếp gần nhất của từng màn hình
    static readonly HashSet<IntPtr> zoomed = new HashSet<IntPtr>();
    static readonly List<KeyValuePair<IntPtr, W.WINDOWPLACEMENT>> undo = new List<KeyValuePair<IntPtr, W.WINDOWPLACEMENT>>();
    static readonly HashSet<IntPtr> undoSet = new HashSet<IntPtr>();
    static bool newBatch;

    // ---------- reading window info / đọc thông tin cửa sổ ----------
    static string Text(IntPtr h, bool cls)
    {
        var sb = new StringBuilder(256);
        if (cls) W.GetClassName(h, sb, sb.Capacity); else W.GetWindowText(h, sb, sb.Capacity);
        return sb.ToString();
    }
    static long Style(IntPtr h, int i) { return W.GetWindowLongPtr(h, i).ToInt64(); }
    static Rectangle R(W.RECT r) { return Rectangle.FromLTRB(r.L, r.T, r.R, r.B); }
    static Rectangle FrameOf(IntPtr h)
    {
        W.RECT r;
        if (W.DwmGetWindowAttribute(h, 9 /*EXTENDED_FRAME_BOUNDS*/, out r, 16) != 0) W.GetWindowRect(h, out r);
        return R(r);
    }
    static bool Cloaked(IntPtr h) { int c; return W.DwmGetWindowAttribute(h, 14, out c, 4) == 0 && c != 0; }
    static W.MONITORINFO MonInfo(IntPtr mon) { var mi = new W.MONITORINFO(); mi.cbSize = Marshal.SizeOf(mi); W.GetMonitorInfo(mon, ref mi); return mi; }

    public static bool Resizable(IntPtr h) { return W.IsWindowVisible(h) && (Style(h, -16) & 0x40000) != 0 && W.GetAncestor(h, 2) == h; }

    // A "real" app window: visible, not an owned/tool window, resizable, not always-on-top.
    // Cửa sổ ứng dụng "thật": hiện, không phải cửa sổ phụ/công cụ, đổi được kích thước, không ghim trên cùng.
    static bool Eligible(IntPtr h)
    {
        if (!W.IsWindowVisible(h)) return false;
        if (W.GetWindow(h, 4 /*GW_OWNER*/) != IntPtr.Zero) return false;
        long ex = Style(h, -20), st = Style(h, -16);
        if ((ex & 0x80) != 0 && (ex & 0x40000) == 0) return false;   // tool window / cửa sổ công cụ
        if ((ex & 0x08000000) != 0) return false;                    // no-activate / không kích hoạt
        if ((ex & 0x8) != 0) return false;                           // always on top / luôn ở trên
        if ((st & 0x40000) == 0) return false;                       // not resizable / không đổi được kích thước
        if (W.GetWindowTextLength(h) == 0) return false;
        uint pid; W.GetWindowThreadProcessId(h, out pid);
        if (pid == Self) return false;
        string c = Text(h, true);
        return !(c == "Progman" || c == "WorkerW" || c.StartsWith("Shell_"));
    }

    static string ProcName(IntPtr h, Dictionary<uint, string> cache)
    {
        uint pid; W.GetWindowThreadProcessId(h, out pid);
        string n;
        if (cache != null && cache.TryGetValue(pid, out n)) return n;
        try { using (var p = Process.GetProcessById((int)pid)) n = p.ProcessName; } catch { n = "?"; }
        if (cache != null) cache[pid] = n;
        return n;
    }
    public static string ProcOf(IntPtr h) { return ProcName(h, null); }

    // auto=true: also collect minimized/maximized/other-desktop windows (marked Parked) to keep their slots.
    // Returned order = z-order: topmost window first.
    // auto=true: lấy cả cửa sổ đang thu nhỏ/phóng to/ở desktop khác (đánh dấu Parked) để giữ chỗ của chúng.
    // Thứ tự trả về = thứ tự chồng (z-order): cửa sổ trên cùng trước.
    public static List<Win> Collect(bool auto)
    {
        var list = new List<Win>();
        var cache = new Dictionary<uint, string>();
        W.EnumWindows(delegate (IntPtr h, IntPtr l)
        {
            if (!Eligible(h)) return true;
            bool iconic = W.IsIconic(h), cloaked = Cloaked(h);
            if (!auto && (iconic || cloaked)) return true;
            string p = ProcName(h, cache);
            Role r = Settings.RoleOf(p);
            if (r == Role.Float) return true;
            list.Add(new Win
            {
                H = h, Mon = W.MonitorFromWindow(h, 2), Title = Text(h, false), Cls = Text(h, true), Proc = p, Role = r,
                Frame = FrameOf(h), Parked = auto && (iconic || cloaked || W.IsZoomed(h))
            });
            return true;
        }, IntPtr.Zero);
        return list;
    }

    // ---------- layout / bố cục ----------
    static List<Win> MainsOf(List<Win> ws)
    {
        return ws.Where(x => x.Role == Role.Main).Concat(ws.Where(x => x.Role == Role.Normal)).ToList();
    }

    // Grid: pick the row count whose cells are closest to a 1.4 aspect ratio with the fewest empty cells.
    // Lưới: chọn số hàng sao cho ô gần tỷ lệ 1.4 và ít ô trống nhất.
    static int BestRows(Rectangle a, int n, int g)
    {
        int bestRows = 1; double best = double.MaxValue;
        for (int rows = 1; rows <= n; rows++)
        {
            int cols = (n + rows - 1) / rows;
            double cw = (a.Width - (cols - 1) * g) / (double)cols, ch = (a.Height - (rows - 1) * g) / (double)rows;
            double score = Math.Abs(Math.Log(cw / ch / 1.4)) + 0.3 * (rows * cols - n);
            if (score < best) { best = score; bestRows = rows; }
        }
        return bestRows;
    }

    // Tree for the main apps. The first cell is the main cell.
    // Cây cho các ứng dụng chính. Ô đầu tiên là ô chính.
    static Node BuildMain(List<Win> ms, Rectangle a, string o)
    {
        int n = ms.Count;
        bool land = a.Width >= a.Height;
        var leaves = ms.Select(Node.L).ToList();
        if (n == 1) return leaves[0];
        if (n == 2) return Node.S(land, o + "m2", leaves, null);
        if (n == 3 && (double)a.Width / a.Height >= 2.1) return Node.S(true, o + "m3w", leaves, null);   // ultra-wide: 3 columns / màn siêu rộng: 3 cột
        if (n == 3) return Node.S(land, o + "m3", new[] { leaves[0], Node.S(!land, o + "m3s", leaves.Skip(1), null) }, null);
        int rows = BestRows(a, n, Settings.Gap), bas = n / rows, rem = n % rows, idx = 0;
        var rowNodes = new List<Node>();
        for (int i = 0; i < rows; i++)   // upper rows get fewer windows -> wider cells / hàng trên ít cửa sổ hơn -> ô rộng hơn
        {
            int c = bas + (i >= rows - rem ? 1 : 0);
            rowNodes.Add(Node.S(true, o + "m" + n + "r" + i, leaves.Skip(idx).Take(c), null));
            idx += c;
        }
        return Node.S(false, o + "m" + n + "r", rowNodes, null);
    }

    // Side apps (chat, music) go into a narrow column on the right (portrait: bottom row); the rest is for main apps.
    // Ứng dụng phụ (chat, nhạc) vào cột hẹp bên phải (màn dọc: hàng dưới); phần còn lại cho ứng dụng chính.
    static Node Build(List<Win> ws, Rectangle a)
    {
        bool land = a.Width >= a.Height;
        string o = land ? "L:" : "P:";
        var mains = MainsOf(ws);
        var sides = ws.Where(x => x.Role == Role.Side).ToList();
        if (mains.Count == 0) { mains = sides; sides = new List<Win>(); }
        if (sides.Count == 0) return BuildMain(mains, a, o);
        var def = land ? new[] { 0.76, 0.24 } : new[] { 0.7, 0.3 };
        double mw = Settings.Weights(o + "side", 2, def)[0];
        Rectangle ma = land ? new Rectangle(a.X, a.Y, (int)(a.Width * mw), a.Height) : new Rectangle(a.X, a.Y, a.Width, (int)(a.Height * mw));
        return Node.S(land, o + "side", new[] { BuildMain(mains, ma, o), Node.S(!land, o + "s" + sides.Count, sides.Select(Node.L), null) }, def);
    }

    static void Assign(Node n, Rectangle r, int g)
    {
        n.Rect = r;
        if (n.Leaf != null) return;
        int k = n.Kids.Count, start = 0;
        var w = Settings.Weights(n.Key, k, n.Def);
        int total = (n.Side ? r.Width : r.Height) - g * (k - 1);
        double acc = 0;
        for (int i = 0; i < k; i++)
        {
            acc += w[i];
            int end = i == k - 1 ? total : (int)Math.Round(total * acc), off = start + i * g;
            Assign(n.Kids[i], n.Side ? new Rectangle(r.X + off, r.Y, end - start, r.Height) : new Rectangle(r.X, r.Y + off, r.Width, end - start), g);
            start = end;
        }
    }

    static void Leaves(Node n, List<KeyValuePair<Win, Rectangle>> res)
    {
        if (n.Leaf != null) res.Add(new KeyValuePair<Win, Rectangle>(n.Leaf, n.Rect));
        else foreach (var c in n.Kids) Leaves(c, res);
    }

    static List<KeyValuePair<Win, Rectangle>> Compute(IntPtr mon, List<Win> ws)
    {
        var res = new List<KeyValuePair<Win, Rectangle>>();
        if (ws.Count == 0) return res;
        int g = Settings.Gap;
        Rectangle wa = R(MonInfo(mon).rcWork);
        Rectangle a = new Rectangle(wa.X + g, wa.Y + g, wa.Width - 2 * g, wa.Height - 2 * g);
        Node root = Build(ws, a);
        Assign(root, a, g);
        trees[mon] = root;
        Leaves(root, res);
        return res;
    }

    static bool FindPath(Node n, IntPtr h, List<Node> path)
    {
        path.Add(n);
        if (n.Leaf != null ? n.Leaf.H == h : n.Kids.Any(c => FindPath(c, h, path))) return true;
        path.RemoveAt(path.Count - 1);
        return false;
    }

    // The user dragged a window edge: find exactly the divider on that edge and move it; only the cell on
    // the other side of the divider shrinks/grows, other cells stay. The new ratio is remembered.
    // Người dùng kéo cạnh cửa sổ: tìm đúng đường chia nằm ở cạnh đó, dịch nó theo; chỉ ô bên kia
    // đường chia co lại/giãn ra, các ô khác giữ nguyên. Tỉ lệ mới được nhớ cho lần sau.
    static void Learn(IntPtr mon, Win me)
    {
        Node root; Rectangle t;
        if (!trees.TryGetValue(mon, out root) || !targets.TryGetValue(me.H, out t)) return;
        var path = new List<Node>();
        if (!FindPath(root, me.H, path)) return;
        int g = Settings.Gap;
        Rectangle f = me.Frame;
        for (int d = 0; d < path.Count - 1; d++)
        {
            Node node = path[d], child = path[d + 1];
            int i = node.Kids.IndexOf(child), k = node.Kids.Count;
            bool s = node.Side;
            int cs = s ? child.Rect.Left : child.Rect.Top, ce = s ? child.Rect.Right : child.Rect.Bottom;
            int ts = s ? t.Left : t.Top, te = s ? t.Right : t.Bottom;
            int fs = s ? f.Left : f.Top, fe = s ? f.Right : f.Bottom;
            double total = (s ? node.Rect.Width : node.Rect.Height) - g * (k - 1);
            double[] px = Settings.Weights(node.Key, k, node.Def).Select(x => x * total).ToArray();
            bool hit = false;
            if (i < k - 1 && Math.Abs(te - ce) <= 2 && Math.Abs(fe - ce) > 12) { Shift(px, i, fe - ce, total); hit = true; }
            if (i > 0 && Math.Abs(ts - cs) <= 2 && Math.Abs(fs - cs) > 12) { Shift(px, i - 1, fs - cs, total); hit = true; }
            if (hit) Settings.SetWeights(node.Key, px.Select(x => x / total).ToArray());
        }
    }

    // Move the divider between cell a and cell a+1 by dlt pixels; each cell keeps at least 10%.
    // Dịch đường chia giữa ô a và ô a+1 một đoạn dlt pixel; mỗi ô giữ tối thiểu 10%.
    static void Shift(double[] px, int a, double dlt, double total)
    {
        double min = total * 0.1;
        dlt = Math.Max(min - px[a], Math.Min(px[a + 1] - min, dlt));
        px[a] += dlt;
        px[a + 1] -= dlt;
    }

    static void CollectKeys(Node n, List<string> ks)
    {
        if (n.Leaf != null) return;
        ks.Add(n.Key);
        foreach (var c in n.Kids) CollectKeys(c, ks);
    }

    // Re-split the current monitor evenly (keeps the side-app column width).
    // Chia đều lại màn hình đang dùng (giữ độ rộng cột ứng dụng phụ).
    public static void Equalize()
    {
        IntPtr mon;
        using (new DpiScope())
        {
            IntPtr fg = W.GetAncestor(W.GetForegroundWindow(), 3);
            if (fg != IntPtr.Zero && Eligible(fg)) mon = W.MonitorFromWindow(fg, 2);
            else if (W.IsWindow(LastFg)) mon = W.MonitorFromWindow(LastFg, 2);
            else { W.POINT p; W.GetCursorPos(out p); mon = W.MonitorFromPoint(p, 2); }
        }
        Node root;
        if (trees.TryGetValue(mon, out root))
        {
            var ks = new List<string>();
            CollectKeys(root, ks);
            Settings.ClearWeights(ks.Where(k => !k.EndsWith(":side")));
        }
        if (Settings.Auto) AutoPass(true, false, mon); else Arrange(false, false);
    }

    // ---------- placing windows / đặt cửa sổ ----------
    static string Sig(IEnumerable<IntPtr> hs) { return string.Join(",", hs.Select(h => h.ToInt64().ToString())); }

    static void LayoutMonitor(IntPtr mon, List<Win> ws)
    {
        sigs[mon] = Sig(ws.Select(x => x.H));
        if (ws.Count == 0) return;
        foreach (var kv in Compute(mon, ws)) { targets[kv.Key.H] = kv.Value; Place(kv.Key.H, kv.Value); }
    }

    static bool Near(Rectangle a, Rectangle b)
    {
        return Math.Abs(a.Left - b.Left) <= 3 && Math.Abs(a.Top - b.Top) <= 3 && Math.Abs(a.Right - b.Right) <= 3 && Math.Abs(a.Bottom - b.Bottom) <= 3;
    }

    static void StartBatch() { newBatch = true; }
    static void RecordUndo(IntPtr h)
    {
        if (newBatch) { undo.Clear(); undoSet.Clear(); newBatch = false; }
        if (!undoSet.Add(h)) return;
        var wp = new W.WINDOWPLACEMENT(); wp.length = Marshal.SizeOf(wp);
        if (W.GetWindowPlacement(h, ref wp)) undo.Add(new KeyValuePair<IntPtr, W.WINDOWPLACEMENT>(h, wp));
    }

    static void Place(IntPtr h, Rectangle t)
    {
        bool z = W.IsZoomed(h);
        if (!z && Near(FrameOf(h), t)) return;   // already in place: don't touch it, no flicker / đã đúng chỗ: không động vào, không nháy hình
        RecordUndo(h);
        if (z) W.ShowWindow(h, 9 /*SW_RESTORE*/);
        W.RECT wr; W.GetWindowRect(h, out wr);
        Rectangle f = FrameOf(h);
        // Windows 10/11 windows have an invisible border: compensate so the gaps between cells are even.
        // Windows 10/11 có viền trong suốt quanh cửa sổ: bù lại để khoảng cách giữa các ô đều nhau.
        int l = f.Left - wr.L, tp = f.Top - wr.T, r = wr.R - f.Right, b = wr.B - f.Bottom;
        if (l < 0 || l > 40) l = 0;
        if (tp < 0 || tp > 40) tp = 0;
        if (r < 0 || r > 40) r = 0;
        if (b < 0 || b > 40) b = 0;
        // NOZORDER | NOACTIVATE | NOOWNERZORDER | ASYNCWINDOWPOS (don't hang if the other app is slow / không treo nếu ứng dụng kia chậm)
        W.SetWindowPos(h, IntPtr.Zero, t.X - l, t.Y - tp, t.Width + l + r, t.Height + tp + b, 0x4 | 0x10 | 0x200 | 0x4000);
    }

    static void Relayout(IntPtr mon, Dictionary<IntPtr, Win> dict)
    {
        List<IntPtr> lst;
        if (!order.TryGetValue(mon, out lst)) return;
        lst.RemoveAll(h => !dict.ContainsKey(h));
        LayoutMonitor(mon, lst.Where(h => !dict[h].Parked).Select(h => dict[h]).ToList());
    }

    static Win Active(List<Win> wins)
    {
        IntPtr fg = W.GetAncestor(W.GetForegroundWindow(), 3 /*GA_ROOTOWNER*/);
        return wins.FirstOrDefault(x => x.H == fg && !x.Parked) ?? wins.FirstOrDefault(x => x.H == LastFg && !x.Parked);
    }

    static bool IsFullscreen(IntPtr mon)
    {
        IntPtr fg = W.GetForegroundWindow();
        if (fg == IntPtr.Zero || W.IsZoomed(fg) || W.MonitorFromWindow(fg, 2) != mon) return false;
        string c = Text(fg, true);
        if (c == "Progman" || c == "WorkerW") return false;
        W.RECT r; W.GetWindowRect(fg, out r);
        var m = MonInfo(mon).rcMonitor;
        return r.L <= m.L && r.T <= m.T && r.R >= m.R && r.B >= m.B;
    }

    // ---------- manual arrange / sắp xếp bằng tay ----------
    public static List<KeyValuePair<Win, Rectangle>> Arrange(bool all, bool dry)
    {
        using (new DpiScope())
        {
            var wins = Collect(false);
            Win active = Active(wins);
            IntPtr target;
            if (active != null) target = active.Mon;
            else { W.POINT p; W.GetCursorPos(out p); target = W.MonitorFromPoint(p, 2); }
            var mons = all ? wins.Select(x => x.Mon).Distinct().ToList() : new List<IntPtr> { target };
            var plan = new List<KeyValuePair<Win, Rectangle>>();
            StartBatch();
            foreach (IntPtr mon in mons)
            {
                var group = wins.Where(x => x.Mon == mon).ToList();
                if (active != null && group.Remove(active)) group.Insert(0, active);
                if (dry) { plan.AddRange(Compute(mon, group)); continue; }
                foreach (var l in order.Values) l.RemoveAll(h => group.Any(x => x.H == h));
                order[mon] = group.Select(x => x.H).ToList();
                LayoutMonitor(mon, group);
                plan.AddRange(group.Select(x => new KeyValuePair<Win, Rectangle>(x, targets[x.H])));
            }
            return plan;
        }
    }

    public static int Undo()
    {
        int n = 0;
        foreach (var kv in undo)
        {
            if (!W.IsWindow(kv.Key)) continue;
            var wp = kv.Value;
            if (W.SetWindowPlacement(kv.Key, ref wp)) n++;
        }
        undo.Clear(); undoSet.Clear();
        return n;
    }

    // ---------- auto mode / chế độ tự động ----------
    public static bool Known(IntPtr h) { return order.Values.Any(l => l.Contains(h)); }

    // Update the cell order from the current windows. Returns the monitors whose window set changed.
    // Cập nhật thứ tự ô theo các cửa sổ hiện có. Trả về các màn hình có tập cửa sổ thay đổi.
    static HashSet<IntPtr> Sync(List<Win> wins, List<IntPtr> added)
    {
        var present = wins.ToDictionary(x => x.H);
        foreach (var kv in order)   // drop closed windows; windows moved to another monitor leave the old one / bỏ cửa sổ đã đóng; cửa sổ đã sang màn hình khác thì gỡ khỏi màn hình cũ
            kv.Value.RemoveAll(h => { Win w; return !present.TryGetValue(h, out w) || (!w.Parked && w.Mon != kv.Key); });
        foreach (var w in wins)     // new window: append to the end of its monitor / cửa sổ mới: thêm vào cuối màn hình của nó
        {
            if (w.Parked || Known(w.H)) continue;
            List<IntPtr> l;
            if (!order.TryGetValue(w.Mon, out l)) order[w.Mon] = l = new List<IntPtr>();
            l.Add(w.H);
            added.Add(w.H);
        }
        var changed = new HashSet<IntPtr>();
        foreach (var kv in order)
        {
            string s = Sig(kv.Value.Where(h => !present[h].Parked)), old;
            sigs.TryGetValue(kv.Key, out old);
            if (s != (old ?? "")) changed.Add(kv.Key);
            sigs[kv.Key] = s;
        }
        return changed;
    }

    // place=false: only record the current state (at startup), move nothing.
    // place=false: chỉ ghi nhận hiện trạng (lúc khởi động), không di chuyển gì.
    public static List<IntPtr> AutoPass(bool place, bool forceAll, IntPtr forceMon)
    {
        using (new DpiScope())
        {
            var wins = Collect(true);
            var added = new List<IntPtr>();
            var changed = Sync(wins, added);
            if (!place || !Settings.Auto) return new List<IntPtr>();
            if (forceAll) changed.UnionWith(order.Keys);
            if (forceMon != IntPtr.Zero) changed.Add(forceMon);
            var dict = wins.ToDictionary(x => x.H);
            StartBatch();
            foreach (var mon in changed)
                if (forceAll || !IsFullscreen(mon)) Relayout(mon, dict);
            return added;
        }
    }

    // Newly opened apps often resize themselves after appearing: place them once more.
    // Ứng dụng mới mở thường tự đặt lại kích thước sau khi hiện: đặt lại một lần nữa.
    public static void Settle(List<IntPtr> hs)
    {
        using (new DpiScope())
            foreach (var h in hs)
            {
                Rectangle t;
                if (W.IsWindow(h) && targets.TryGetValue(h, out t) && !W.IsIconic(h) && !W.IsZoomed(h)) Place(h, t);
            }
    }

    static bool Under(IntPtr h, Point p) { Rectangle t; return targets.TryGetValue(h, out t) && t.Contains(p); }

    // The user just moved/resized a window with the mouse.
    // Người dùng vừa kéo/đổi kích thước một cửa sổ bằng chuột.
    public static bool OnUserMoved(IntPtr h)
    {
        if (!Settings.Auto || !targets.ContainsKey(h)) return false;
        IntPtr oldMon = IntPtr.Zero; List<IntPtr> lst = null;
        foreach (var kv in order) if (kv.Value.Contains(h)) { oldMon = kv.Key; lst = kv.Value; }
        if (lst == null) return false;
        using (new DpiScope())
        {
            var wins = Collect(true);
            var dict = wins.ToDictionary(x => x.H);
            Win me;
            if (!dict.TryGetValue(h, out me) || me.Parked) return false;
            W.POINT p; W.GetCursorPos(out p);
            var pt = new Point(p.X, p.Y);
            StartBatch();
            if (me.Mon != oldMon)   // dragged to another monitor: insert at the cell under the cursor / kéo sang màn hình khác: chèn vào ô dưới con trỏ
            {
                lst.Remove(h);
                List<IntPtr> dst;
                if (!order.TryGetValue(me.Mon, out dst)) order[me.Mon] = dst = new List<IntPtr>();
                int idx = dst.FindIndex(x => Under(x, pt));
                if (idx < 0) dst.Add(h); else dst.Insert(idx, h);
                Relayout(oldMon, dict);
                Relayout(me.Mon, dict);
                return true;
            }
            Rectangle t = targets[h];
            if (Math.Abs(me.Frame.Width - t.Width) > 12 || Math.Abs(me.Frame.Height - t.Height) > 12)
                Learn(oldMon, me);   // edge drag: move the divider, remember the ratio / kéo cạnh: dịch đường chia, nhớ tỉ lệ
            else
            {
                int j = lst.FindIndex(x => x != h && Under(x, pt));   // dropped on another cell: swap / thả vào ô khác: đổi chỗ
                if (j >= 0) { int i = lst.IndexOf(h); lst[i] = lst[j]; lst[j] = h; }
            }
            Relayout(oldMon, dict);
            return true;
        }
    }

    // Location events: only relevant when a window was just maximized/restored or changed monitor (e.g. Win+Shift+arrow).
    // Sự kiện vị trí: chỉ quan tâm khi cửa sổ vừa phóng to/khôi phục, hoặc đổi màn hình (vd Win+Shift+mũi tên).
    public static bool LocationMatters(IntPtr h)
    {
        if (W.GetAncestor(h, 2) != h) return false;
        bool z = W.IsZoomed(h);
        if (z != zoomed.Contains(h)) { if (z) zoomed.Add(h); else zoomed.Remove(h); return true; }
        foreach (var kv in order)
            if (kv.Value.Contains(h)) return !z && !W.IsIconic(h) && W.MonitorFromWindow(h, 2) != kv.Key;
        return false;
    }

    public static void NoteForeground(IntPtr h)
    {
        h = W.GetAncestor(h, 3);
        if (h != IntPtr.Zero && Eligible(h) && !Cloaked(h)) LastFg = h;
    }
}

class HotkeyWindow : NativeWindow
{
    public event Action<int> Pressed;
    public HotkeyWindow() { CreateHandle(new CreateParams()); }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x312 && Pressed != null) Pressed(m.WParam.ToInt32());
        base.WndProc(ref m);
    }
}

class TrayApp : ApplicationContext
{
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run", Name = "SapXepCuaSo";
    readonly NotifyIcon tray;
    readonly HotkeyWindow hk = new HotkeyWindow();
    ToolStripMenuItem autoItem, roleMenu;
    readonly System.Windows.Forms.Timer debounce = new System.Windows.Forms.Timer { Interval = 450 };
    readonly System.Windows.Forms.Timer settle = new System.Windows.Forms.Timer { Interval = 1500 };
    readonly List<IntPtr> pending = new List<IntPtr>();
    readonly List<IntPtr> hooks = new List<IntPtr>();
    readonly W.WinEventProc proc;

    static string AppName { get { return L.T("Window Arranger", "Sắp xếp cửa sổ"); } }

    public TrayApp()
    {
        tray = new NotifyIcon { Icon = MakeIcon(), Visible = true };
        BuildMenu();
        tray.MouseClick += (s, e) => { if (e.Button == MouseButtons.Left) Arranger.Arrange(false, false); };

        // Hotkeys / Phím tắt
        const uint ALT = 1, WIN = 8, NOREPEAT = 0x4000;
        var keys = new[] { new { Id = 1, Vk = 0x41u, N = "Win+Alt+A" }, new { Id = 2, Vk = 0x53u, N = "Win+Alt+S" }, new { Id = 3, Vk = 0x5Au, N = "Win+Alt+Z" }, new { Id = 4, Vk = 0x51u, N = "Win+Alt+Q" }, new { Id = 5, Vk = 0x45u, N = "Win+Alt+E" } };
        var failed = keys.Where(k => !W.RegisterHotKey(hk.Handle, k.Id, WIN | ALT | NOREPEAT, k.Vk)).Select(k => k.N).ToList();
        hk.Pressed += id =>
        {
            if (id == 1) Arranger.Arrange(false, false);
            else if (id == 2) Arranger.Arrange(true, false);
            else if (id == 3) Arranger.Undo();
            else if (id == 4) ToggleAuto();
            else Arranger.Equalize();
        };
        if (failed.Count > 0)
            tray.ShowBalloonTip(4000, AppName, L.T("These hotkeys are taken by another app: ", "Phím tắt đã bị ứng dụng khác chiếm: ") + string.Join(", ", failed) + L.T(". You can still use the tray icon.", ". Vẫn dùng được qua biểu tượng ở khay."), ToolTipIcon.Warning);

        // Watch window events system-wide (no injection into other processes).
        // Theo dõi sự kiện cửa sổ của toàn hệ thống (không chèn vào tiến trình khác).
        Arranger.AutoPass(false, false, IntPtr.Zero);   // record the current state, move nothing yet / ghi nhận hiện trạng, chưa di chuyển gì
        proc = OnEvent;
        uint[][] ranges = { new uint[] { 0x3, 0x3 }, new uint[] { 0xB, 0xB }, new uint[] { 0x16, 0x17 }, new uint[] { 0x8001, 0x8003 }, new uint[] { 0x800B, 0x800C }, new uint[] { 0x8017, 0x8018 } };
        foreach (var r in ranges) hooks.Add(W.SetWinEventHook(r[0], r[1], IntPtr.Zero, proc, 0, 0, 0x2 /*SKIPOWNPROCESS*/));

        debounce.Tick += delegate
        {
            if ((W.GetAsyncKeyState(0x01) & 0x8000) != 0) return;   // mouse button held (dragging a tab/window): wait for release / đang giữ chuột (kéo tab, kéo cửa sổ): đợi thả ra
            debounce.Stop();
            var added = Arranger.AutoPass(true, false, IntPtr.Zero);
            if (added.Count > 0) { pending.AddRange(added); settle.Stop(); settle.Start(); }
        };
        settle.Tick += delegate { settle.Stop(); Arranger.Settle(pending); pending.Clear(); };
    }

    // (Re)build the tray menu in the current language.
    // Dựng (lại) menu khay theo ngôn ngữ hiện tại.
    void BuildMenu()
    {
        var old = tray.ContextMenuStrip;
        var menu = new ContextMenuStrip();
        menu.Items.Add(new ToolStripMenuItem(AppName + " " + Program.Version) { Enabled = false });
        menu.Items.Add(new ToolStripSeparator());
        Add(menu, L.T("Arrange current monitor", "Sắp xếp màn hình đang dùng"), "Win+Alt+A", delegate { Arranger.Arrange(false, false); });
        Add(menu, L.T("Arrange every monitor", "Sắp xếp từng màn hình"), "Win+Alt+S", delegate { Arranger.Arrange(true, false); });
        Add(menu, L.T("Undo", "Hoàn tác"), "Win+Alt+Z", delegate { Arranger.Undo(); });
        menu.Items.Add(new ToolStripSeparator());

        autoItem = Add(menu, L.T("Auto arrange", "Tự động sắp xếp"), "Win+Alt+Q", delegate { ToggleAuto(); });
        autoItem.Checked = Settings.Auto;

        roleMenu = new ToolStripMenuItem(L.T("Role of the last used window", "Vai trò của cửa sổ vừa dùng"));
        var roleChoices = new[]
        {
            new { T = L.T("Main: prefers a large cell", "Chính: ưu tiên ô lớn"), R = (Role?)Role.Main },
            new { T = L.T("Normal", "Bình thường"), R = (Role?)Role.Normal },
            new { T = L.T("Side: narrow column at the side", "Phụ: cột hẹp bên cạnh"), R = (Role?)Role.Side },
            new { T = L.T("Don't arrange (leave free)", "Không sắp xếp (để tự do)"), R = (Role?)Role.Float },
            new { T = L.T("Default", "Theo mặc định"), R = (Role?)null },
        };
        foreach (var c in roleChoices)
        {
            Role? rv = c.R;
            var it = new ToolStripMenuItem(c.T) { Tag = rv };
            it.Click += delegate
            {
                IntPtr h = Arranger.LastFg;
                if (!W.IsWindow(h)) return;
                Settings.SetRole(Arranger.ProcOf(h), rv);
                Arranger.AutoPass(true, false, W.MonitorFromWindow(h, 2));
            };
            roleMenu.DropDownItems.Add(it);
        }
        menu.Items.Add(roleMenu);

        var gap = new ToolStripMenuItem(L.T("Gap between windows", "Khoảng cách giữa cửa sổ"));
        foreach (int g in new[] { 0, 4, 8, 16 })
        {
            int v = g;
            var it = new ToolStripMenuItem(g + " px") { Checked = g == Settings.Gap };
            it.Click += delegate
            {
                Settings.Gap = v; Settings.Save();
                foreach (ToolStripMenuItem o in gap.DropDownItems) o.Checked = o == it;
                Arranger.AutoPass(true, true, IntPtr.Zero);
            };
            gap.DropDownItems.Add(it);
        }
        menu.Items.Add(gap);
        Add(menu, L.T("Re-split this monitor evenly", "Chia đều lại màn hình này"), "Win+Alt+E", delegate { Arranger.Equalize(); });
        Add(menu, L.T("Forget all learned ratios", "Xoá mọi tỉ lệ đã học"), null, delegate { Settings.ClearWeights(null); Arranger.AutoPass(true, true, IntPtr.Zero); });

        // Language: Auto / English / Tiếng Việt (always shown in both languages so it can be found).
        // Ngôn ngữ: Tự động / English / Tiếng Việt (luôn ghi cả hai thứ tiếng để dễ tìm).
        var lang = new ToolStripMenuItem("Language / Ngôn ngữ");
        foreach (var c in new[] { new { V = "auto", T = L.T("Auto (follow Windows)", "Tự động (theo Windows)") }, new { V = "en", T = "English" }, new { V = "vi", T = "Tiếng Việt" } })
        {
            string v = c.V;
            var it = new ToolStripMenuItem(c.T) { Checked = L.Choice == v };
            it.Click += delegate { L.Choice = v; Settings.Save(); BuildMenu(); };
            lang.DropDownItems.Add(it);
        }
        menu.Items.Add(lang);

        var startup = Add(menu, L.T("Start with Windows", "Khởi động cùng Windows"), null, null);
        startup.Checked = IsAutoStart();
        startup.Click += delegate { SetAutoStart(!startup.Checked); startup.Checked = IsAutoStart(); };
        menu.Items.Add(new ToolStripSeparator());
        Add(menu, L.T("Exit", "Thoát"), null, delegate { ExitThread(); });
        menu.Opening += delegate { UpdateRoleMenu(); };

        tray.ContextMenuStrip = menu;
        if (old != null) old.Dispose();
        UpdateTip();
    }

    void OnEvent(IntPtr hook, uint ev, IntPtr h, int obj, int child, uint thread, uint time)
    {
        if (h == IntPtr.Zero || obj != 0 || child != 0) return;
        switch (ev)
        {
            case 0x3: Arranger.NoteForeground(h); return;                          // foreground window changed / đổi cửa sổ đang chọn
            case 0xB: if (!Arranger.OnUserMoved(h)) Schedule(); return;            // move/resize finished / kết thúc kéo/đổi kích thước
            case 0x800B: if (Arranger.LocationMatters(h)) Schedule(); return;      // location changed / maximized / đổi vị trí / phóng to
            case 0x8001: if (Arranger.Known(h)) Schedule(); return;                // window destroyed / đóng cửa sổ
            case 0x800C: if (!Arranger.Known(h) && Arranger.Resizable(h)) Schedule(); return;   // new window just got its title / cửa sổ mới vừa có tiêu đề
            default: if (Arranger.Known(h) || Arranger.Resizable(h)) Schedule(); return;        // show/hide/minimize/restore/desktop switch / hiện/ẩn/thu nhỏ/khôi phục/đổi desktop
        }
    }

    void Schedule() { debounce.Stop(); debounce.Start(); }

    void ToggleAuto()
    {
        Settings.Auto = !Settings.Auto; Settings.Save();
        autoItem.Checked = Settings.Auto;
        UpdateTip();
        if (Settings.Auto) Arranger.AutoPass(true, true, IntPtr.Zero);
        tray.ShowBalloonTip(1500, AppName, Settings.Auto ? L.T("Auto arrange is on", "Đã bật tự động sắp xếp") : L.T("Auto arrange is off", "Đã tắt tự động sắp xếp"), ToolTipIcon.None);
    }

    // Tray tooltip (max 63 characters). Chú thích ở khay (tối đa 63 ký tự).
    void UpdateTip() { tray.Text = AppName + L.T(" – auto: ", " – tự động: ") + (Settings.Auto ? L.T("on", "bật") : L.T("off", "tắt")); }

    static string RoleName(Role r)
    {
        switch (r)
        {
            case Role.Main: return L.T("main", "chính");
            case Role.Side: return L.T("side", "phụ");
            case Role.Float: return L.T("not arranged", "không sắp xếp");
            default: return L.T("normal", "bình thường");
        }
    }

    void UpdateRoleMenu()
    {
        IntPtr h = Arranger.LastFg;
        bool ok = h != IntPtr.Zero && W.IsWindow(h);
        roleMenu.Enabled = ok;
        if (!ok) { roleMenu.Text = L.T("Window role (no window selected yet)", "Vai trò cửa sổ (chưa chọn cửa sổ nào)"); return; }
        string p = Arranger.ProcOf(h);
        roleMenu.Text = L.T("Role of ", "Vai trò của ") + p;
        Role cur = Settings.RoleOf(p);
        bool ov = Settings.HasOverride(p);
        foreach (ToolStripMenuItem it in roleMenu.DropDownItems)
        {
            var t = (Role?)it.Tag;
            it.Checked = t.HasValue ? ov && t.Value == cur : !ov;
            if (!t.HasValue) it.Text = L.T("Default (", "Theo mặc định (") + RoleName(Settings.DefaultRole(p)) + ")";
        }
    }

    static ToolStripMenuItem Add(ContextMenuStrip m, string text, string keys, EventHandler click)
    {
        var it = new ToolStripMenuItem(text, null, click);
        if (keys != null) it.ShortcutKeyDisplayString = keys;
        m.Items.Add(it);
        return it;
    }

    static bool IsAutoStart()
    {
        using (var k = Registry.CurrentUser.OpenSubKey(RunKey)) return k != null && k.GetValue(Name) != null;
    }
    static void SetAutoStart(bool on)
    {
        using (var k = Registry.CurrentUser.CreateSubKey(RunKey))
            if (on) k.SetValue(Name, "\"" + Application.ExecutablePath + "\""); else k.DeleteValue(Name, false);
    }

    // Icon drawn in code, no .ico file needed.
    // Biểu tượng vẽ bằng mã, không cần tệp .ico.
    static Icon MakeIcon()
    {
        var bmp = new Bitmap(32, 32);
        using (var gr = Graphics.FromImage(bmp))
        using (var b1 = new SolidBrush(Color.FromArgb(0, 120, 212)))
        using (var b2 = new SolidBrush(Color.FromArgb(96, 205, 255)))
        {
            gr.Clear(Color.Transparent);
            gr.FillRectangle(b1, 2, 2, 16, 28);
            gr.FillRectangle(b2, 20, 2, 10, 13);
            gr.FillRectangle(b2, 20, 17, 10, 13);
        }
        return Icon.FromHandle(bmp.GetHicon());
    }

    protected override void ExitThreadCore()
    {
        foreach (var h in hooks) W.UnhookWinEvent(h);
        debounce.Stop(); settle.Stop();
        tray.Visible = false;
        hk.DestroyHandle();
        base.ExitThreadCore();
    }
}

static class Program
{
    public const string Version = "1.0.0";
    [STAThread]
    static int Main(string[] args)
    {
        W.SetProcessDpiAwarenessContext(new IntPtr(-2)); // UI: system DPI aware / giao diện: system aware
        Settings.Load();
        if (args.Contains("--lang=en")) L.Choice = "en";
        if (args.Contains("--lang=vi")) L.Choice = "vi";
        bool all = args.Contains("--all"), dry = args.Contains("--dry"), now = args.Contains("--now");

        if (dry)
        {
            var o = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true };
            var plan = Arranger.Arrange(all, true);
            o.WriteLine(L.T("Plan ({0} windows, nothing moved):", "Kế hoạch ({0} cửa sổ, không di chuyển):"), plan.Count);
            foreach (var p in plan)
                o.WriteLine(L.T("  [{0} | {1}] {2}\n      now {3}  ->  {4}", "  [{0} | {1}] {2}\n      hiện tại {3}  ->  {4}"), p.Key.Proc, p.Key.Role, p.Key.Title, p.Key.Frame, p.Value);
            return 0;
        }
        if (now || all) { Arranger.Arrange(all, false); return 0; }

        bool created;
        using (new Mutex(true, @"Local\SapXepCuaSo", out created))
        {
            if (!created) return 0; // already running / đã chạy rồi
            Application.EnableVisualStyles();
            Application.Run(new TrayApp());
        }
        return 0;
    }
}
