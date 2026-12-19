//! Drawing layer of the settings window: anti-aliased rounded shapes with GDI+, text with GDI
//! (ClearType). All coordinates passed in are logical pixels (96 DPI); this layer multiplies by
//! the monitor scale. Same design tokens as Gõ Việt (glass panels, pill buttons, tinted icon
//! tiles, two-colour selection ring); only the accent differs: the blue of the icon.
//! Lớp vẽ của cửa sổ cài đặt: hình bo góc khử răng cưa bằng GDI+, chữ bằng GDI (ClearType).
//! Mọi toạ độ truyền vào là điểm ảnh lô-gic (96 DPI); lớp này nhân với tỉ lệ màn hình. Dùng chung
//! bộ token thiết kế với Gõ Việt (tấm kính, nút viên thuốc, ô biểu tượng sắc nhạt, vòng chọn hai
//! màu); chỉ khác màu nhấn: xanh của biểu tượng.

#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::null_mut;
use std::sync::Once;

use windows_sys::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GdiFlush,
    GetTextExtentPoint32W, GetTextFaceW, IntersectClipRect, SelectClipRgn, SelectObject, SetBkMode,
    SetTextColor, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DIB_RGB_COLORS,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HBITMAP,
    HDC, HFONT, HGDIOBJ, TRANSPARENT,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    CombineModeReplace, FillModeAlternate, FlushIntentionSync, GdipAddPathArc, GdipAddPathLine,
    GdipClosePathFigure, GdipCreateFromHDC, GdipCreateLineBrush, GdipCreatePath,
    GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipFillEllipse,
    GdipFillPath, GdipFlush, GdipResetClip, GdipSetClipRectI, GdipSetPixelOffsetMode,
    GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, GpBrush, GpGraphics, GpLineGradient,
    GpPath, GpSolidFill, PixelOffsetModeHalf, PointF, SmoothingModeAntiAlias, WrapModeTileFlipXY,
};

use crate::icon::Image;
use crate::wide;

/// Start GDI+ once for the whole process. / Khởi động GDI+ một lần cho cả tiến trình.
pub fn start_gdiplus() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let mut token: usize = 0;
        unsafe {
            GdiplusStartup(&mut token, &input, null_mut());
        }
    });
}

/// Colour as 0xRRGGBB. / Màu dạng 0xRRGGBB.
pub type Color = u32;

/// Mix two colours: `t` = 0 is `a`, `t` = 1 is `b`. / Trộn hai màu: `t` = 0 là `a`, `t` = 1 là `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}

/// Eight tones for icon tiles (pale background, strong stroke of the same hue).
/// Tám tông ô biểu tượng (nền nhạt, nét đậm cùng sắc).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Blue,
    Sky,
    Green,
    Purple,
    Amber,
    Pink,
    Gray,
    Orange,
}

/// Colours of the interface, light and dark. / Bảng màu của giao diện, bản sáng và bản tối.
#[derive(Clone, Copy)]
pub struct Palette {
    /// Window background. / Nền cửa sổ.
    pub bg: Color,
    /// Three surface layers: big panel, card, control. / Ba lớp mặt: tấm lớn, thẻ, điều khiển.
    pub surface: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub text: Color,
    pub text2: Color,
    pub text3: Color,
    pub border: Color,
    pub border_strong: Color,
    /// Accent, also the first colour of the selection ring. / Màu nhấn, cũng là màu đầu của vòng chọn.
    pub accent: Color,
    pub accent_strong: Color,
    pub on_accent: Color,
    /// Last colour of the selection ring. / Màu cuối của vòng chọn.
    pub ring2: Color,
    /// Highlight on the top edge of a glass panel. / Ánh sáng ở cạnh trên của tấm kính.
    pub edge_light: Color,
    tiles: [(Color, Color); 8],
}

impl Palette {
    /// (background, stroke) of an icon tile tone. / Cặp màu (nền, nét) của một tông ô biểu tượng.
    pub fn tile(&self, tone: Tone) -> (Color, Color) {
        self.tiles[tone as usize]
    }
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: 0x0B0E16,
            surface: 0x171A24,
            surface2: 0x1F2330,
            surface3: 0x292E3D,
            text: 0xE5ECF3,
            text2: 0xC2CEDA,
            text3: 0x8F99AD,
            border: 0x2A2F3D,
            border_strong: 0x3E4555,
            accent: 0x5AA9F5,
            accent_strong: 0x9CCBFA,
            on_accent: 0x06162B,
            ring2: 0x4FD6C4,
            edge_light: 0x2C3140,
            tiles: [
                (0x1B2A4A, 0x8FB0F5),
                (0x123446, 0x6CC4EC),
                (0x143629, 0x6FD0A4),
                (0x2B2347, 0xB7A2F0),
                (0x3B2E10, 0xF0C35A),
                (0x402027, 0xF29AA8),
                (0x26313C, 0xAEBCCB),
                (0x3E2615, 0xF5A066),
            ],
        }
    } else {
        Palette {
            bg: 0xEEF3F9,
            surface: 0xFFFFFF,
            surface2: 0xF4F7FB,
            surface3: 0xE8EEF6,
            text: 0x0F1D2E,
            text2: 0x3B4F66,
            text3: 0x64788F,
            border: 0xD5E0EC,
            border_strong: 0xB8C8DC,
            accent: 0x0067C0,
            accent_strong: 0x004E94,
            on_accent: 0xFFFFFF,
            ring2: 0x0B8F82,
            edge_light: 0xFFFFFF,
            tiles: [
                (0xDCE8FC, 0x1E4FA8),
                (0xD6EEFB, 0x0B5D8A),
                (0xD4F1E4, 0x0F6343),
                (0xE6DFFB, 0x4F32A8),
                (0xFBEAD1, 0x8F4E06),
                (0xFADCE2, 0x9E2440),
                (0xE2E8F0, 0x33475B),
                (0xFDE4D2, 0x9A3D0A),
            ],
        }
    }
}

/// Text sizes: 12 label, 13 button, 14 body, 16 block title, 20 big title; weights 400 and 600.
/// Các cỡ chữ: 12 nhãn, 13 nút, 14 thân, 16 tiêu đề khối, 20 tiêu đề lớn; hai độ đậm 400 và 600.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// Block title, app name. / Tiêu đề khối, tên ứng dụng.
    Large,
    /// Item name (body, semi-bold). / Tên mục (thân, đậm).
    Item,
    Body,
    Small,
    /// Text on buttons. / Chữ trên nút.
    Button,
    /// Symbols (Segoe MDL2 Assets). / Ký hiệu (phông Segoe MDL2 Assets).
    GlyphSmall,
    /// Key caps (monospace). / Phím tắt (phông đơn cách).
    Key,
    /// Labels inside the layout preview. / Nhãn trong hình xem trước bố cục.
    Tiny,
}

const FONT_COUNT: usize = 8;

/// Fonts created for one monitor scale. / Bộ phông chữ đã tạo cho một tỉ lệ màn hình.
pub struct Fonts {
    handles: [HFONT; FONT_COUNT],
}

fn make_font(height: i32, weight: i32, face: &str) -> HFONT {
    let face = wide(face);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

/// Is this font installed? (When Windows substitutes another, the real face name differs.)
/// Máy có phông này không? (Windows thay phông khác thì tên thật sẽ khác tên đã xin.)
fn has_font(face: &str) -> bool {
    unsafe {
        let hdc = CreateCompatibleDC(null_mut());
        let font = make_font(-16, 400, face);
        let old = SelectObject(hdc, font as HGDIOBJ);
        let mut real = [0u16; 64];
        let len = GetTextFaceW(hdc, real.len() as i32, real.as_mut_ptr());
        SelectObject(hdc, old);
        DeleteObject(font as HGDIOBJ);
        DeleteDC(hdc);
        let real = String::from_utf16_lossy(&real[..(len.max(1) - 1) as usize]);
        real.eq_ignore_ascii_case(face)
    }
}

impl Fonts {
    pub fn new(scale: f32) -> Fonts {
        let pick = |first: &'static str, fallback: &'static str| {
            if has_font(first) {
                first
            } else {
                fallback
            }
        };
        let body = pick("Segoe UI Variable Text", "Segoe UI");
        let display = pick("Segoe UI Variable Display", "Segoe UI");
        let mono = pick("Cascadia Mono", "Consolas");
        let make =
            |height: f32, weight: i32, face: &str| make_font(-(height * scale).round() as i32, weight, face);
        Fonts {
            handles: [
                make(16.0, 600, display),
                make(14.0, 600, body),
                make(14.0, 400, body),
                make(12.0, 400, body),
                make(13.0, 600, body),
                make(12.0, 400, "Segoe MDL2 Assets"),
                make(12.0, 400, mono),
                make(11.0, 600, body),
            ],
        }
    }

    pub fn get(&self, size: Size) -> HFONT {
        self.handles[match size {
            Size::Large => 0,
            Size::Item => 1,
            Size::Body => 2,
            Size::Small => 3,
            Size::Button => 4,
            Size::GlyphSmall => 5,
            Size::Key => 6,
            Size::Tiny => 7,
        }]
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in self.handles {
            unsafe {
                DeleteObject(f as HGDIOBJ);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Off-screen surface: draw everything, then copy to the window (no flicker) or save as an image.
/// Mặt vẽ trong bộ nhớ: vẽ xong mới chép lên cửa sổ (không nháy) hoặc ghi ra tệp ảnh.
pub struct Surface {
    pub hdc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub width: i32,
    pub height: i32,
}

impl Surface {
    pub fn new(width: i32, height: i32) -> Option<Surface> {
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height; // top row first / dòng trên cùng trước
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bitmap = CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old = SelectObject(hdc, bitmap as HGDIOBJ);
            Some(Surface {
                hdc,
                bitmap,
                old,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }

    /// The surface as the bytes of a 24-bit BMP file. / Nội dung tệp BMP 24 bit của mặt vẽ.
    pub fn to_bmp(&self) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let row = (w * 3).div_ceil(4) * 4;
        let size = 54 + row * h;
        let mut file = Vec::with_capacity(size);
        file.extend_from_slice(b"BM");
        file.extend_from_slice(&(size as u32).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&(w as i32).to_le_bytes());
        file.extend_from_slice(&(h as i32).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&24u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        let bits = unsafe { std::slice::from_raw_parts(self.bits, w * h * 4) };
        // BMP stores the bottom row first. / BMP xếp dòng dưới cùng trước.
        for y in (0..h).rev() {
            for x in 0..w {
                let i = (y * w + x) * 4;
                file.extend_from_slice(&bits[i..i + 3]);
            }
            file.resize(file.len() + row - w * 3, 0);
        }
        file
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            DeleteObject(self.bitmap as HGDIOBJ);
            DeleteDC(self.hdc);
        }
    }
}

/// A brush on a surface, with the scale and the palette. / Bút vẽ lên một mặt vẽ, kèm tỉ lệ và bảng màu.
pub struct Painter<'a> {
    hdc: HDC,
    g: *mut GpGraphics,
    pub scale: f32,
    pub colors: Palette,
    fonts: &'a Fonts,
    bits: *mut u8,
    width: i32,
    height: i32,
    /// Texts that did not fit their box and were cut (the layout tests read this).
    /// Các dòng chữ không vừa khung nên bị cắt (bài thử bố cục đọc danh sách này).
    cut: RefCell<Vec<String>>,
}

fn argb(color: Color) -> u32 {
    0xFF00_0000 | color
}

fn argb_a(color: Color, a: f32) -> u32 {
    (((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24) | color
}

pub fn colorref(color: Color) -> COLORREF {
    ((color & 0xFF) << 16) | (color & 0xFF00) | (color >> 16)
}

impl<'a> Painter<'a> {
    pub fn new(surface: &Surface, scale: f32, colors: Palette, fonts: &'a Fonts) -> Painter<'a> {
        let mut g: *mut GpGraphics = null_mut();
        unsafe {
            GdipCreateFromHDC(surface.hdc, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            SetBkMode(surface.hdc, TRANSPARENT as i32);
        }
        Painter {
            hdc: surface.hdc,
            g,
            scale,
            colors,
            fonts,
            bits: surface.bits,
            width: surface.width,
            height: surface.height,
            cut: RefCell::new(Vec::new()),
        }
    }

    /// One real pixel, in logical units. / Một điểm ảnh thật, tính theo đơn vị lô-gic.
    pub fn px(&self) -> f32 {
        1.0 / self.scale
    }

    fn rounded_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        let t = self.scale;
        let (x, y, w, h) = (
            (x * t).round(),
            (y * t).round(),
            (w * t).round(),
            (h * t).round(),
        );
        let d = (r * t * 2.0).min(w).min(h);
        let mut path: *mut GpPath = null_mut();
        unsafe {
            GdipCreatePath(FillModeAlternate, &mut path);
            if d < 1.0 {
                GdipAddPathLine(path, x, y, x + w, y);
                GdipAddPathLine(path, x + w, y + h, x, y + h);
            } else {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            }
            GdipClosePathFigure(path);
        }
        path
    }

    fn fill_argb(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = self.rounded_path(x, y, w, h, r);
        let mut brush: *mut GpSolidFill = null_mut();
        unsafe {
            GdipCreateSolidFill(argb, &mut brush);
            GdipFillPath(self.g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        }
    }

    /// Filled rounded box. / Ô bo góc tô đặc.
    pub fn fill(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        self.fill_argb(x, y, w, h, r, argb(color));
    }

    /// Rounded box in a translucent colour, `a` from 0 (clear) to 1 (solid).
    /// Ô bo góc tô màu trong mờ, `a` từ 0 (trong suốt) tới 1 (đặc).
    pub fn fill_alpha(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color, a: f32) {
        self.fill_argb(x, y, w, h, r, argb_a(color, a));
    }

    /// Rounded box with a gradient from `from` to `to`: left to right when `across`, top to
    /// bottom otherwise. Each end is (colour, opacity).
    /// Ô bo góc tô chuyển màu từ `from` sang `to`: trái sang phải khi `across`, trên xuống dưới
    /// khi không. Mỗi đầu là (màu, độ đục).
    pub fn fill_gradient(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        from: (Color, f32),
        to: (Color, f32),
        across: bool,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let t = self.scale;
        // One extra pixel at each end so the box edge never lands where the gradient repeats.
        // Nới hai đầu một điểm ảnh để mép ô không rơi đúng chỗ dải màu lặp lại.
        let (p1, p2) = if across {
            (
                PointF {
                    X: (x * t).round() - 1.0,
                    Y: 0.0,
                },
                PointF {
                    X: ((x + w) * t).round() + 1.0,
                    Y: 0.0,
                },
            )
        } else {
            (
                PointF {
                    X: 0.0,
                    Y: (y * t).round() - 1.0,
                },
                PointF {
                    X: 0.0,
                    Y: ((y + h) * t).round() + 1.0,
                },
            )
        };
        let path = self.rounded_path(x, y, w, h, r);
        let mut brush: *mut GpLineGradient = null_mut();
        unsafe {
            GdipCreateLineBrush(
                &p1,
                &p2,
                argb_a(from.0, from.1),
                argb_a(to.0, to.1),
                WrapModeTileFlipXY,
                &mut brush,
            );
            if !brush.is_null() {
                GdipFillPath(self.g, brush as *mut GpBrush, path);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
    }

    /// Paste an image with an alpha channel, top-left corner at (x, y); the image is already in
    /// real pixels.
    /// Dán một ảnh có kênh trong suốt, góc trên trái tại (x, y); ảnh đã ở cỡ điểm ảnh thật.
    pub fn image(&self, x: f32, y: f32, image: &Image) {
        unsafe {
            GdipFlush(self.g, FlushIntentionSync);
            GdiFlush();
        }
        let (x0, y0) = ((x * self.scale).round() as i32, (y * self.scale).round() as i32);
        let surface = unsafe {
            std::slice::from_raw_parts_mut(self.bits, (self.width * self.height * 4) as usize)
        };
        for j in 0..image.size {
            let dy = y0 + j;
            if dy < 0 || dy >= self.height {
                continue;
            }
            for i in 0..image.size {
                let dx = x0 + i;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let src = &image.px[((j * image.size + i) * 4) as usize..][..4];
                let a = src[3] as u32;
                if a == 0 {
                    continue;
                }
                let dst = &mut surface[((dy * self.width + dx) * 4) as usize..][..3];
                for k in 0..3 {
                    dst[k] = ((src[k] as u32 * a + dst[k] as u32 * (255 - a) + 127) / 255) as u8;
                }
            }
        }
    }

    /// Rounded box with a one-pixel border. / Ô bo góc có viền một điểm ảnh.
    pub fn fill_border(&self, x: f32, y: f32, w: f32, h: f32, r: f32, bg: Color, border: Color) {
        let d = self.px();
        self.fill(x, y, w, h, r, border);
        self.fill(x + d, y + d, w - 2.0 * d, h - 2.0 * d, (r - d).max(0.0), bg);
    }

    pub fn circle(&self, cx: f32, cy: f32, radius: f32, color: Color) {
        let t = self.scale;
        let mut brush: *mut GpSolidFill = null_mut();
        unsafe {
            GdipCreateSolidFill(argb(color), &mut brush);
            GdipFillEllipse(
                self.g,
                brush as *mut GpBrush,
                (cx - radius) * t,
                (cy - radius) * t,
                radius * 2.0 * t,
                radius * 2.0 * t,
            );
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    /// Thin horizontal rule (between rows in a card). / Đường kẻ ngang mảnh (ngăn các dòng trong thẻ).
    pub fn rule(&self, x: f32, y: f32, w: f32, color: Color) {
        self.fill(x, y, w, self.px(), 0.0, color);
    }

    fn frame(&self, x: f32, y: f32, w: f32, h: f32) -> RECT {
        let t = self.scale;
        RECT {
            left: (x * t).round() as i32,
            top: (y * t).round() as i32,
            right: ((x + w) * t).round() as i32,
            bottom: ((y + h) * t).round() as i32,
        }
    }

    fn draw_text(
        &self,
        content: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: Size,
        color: Color,
        align: Align,
    ) {
        if w <= 0.0 {
            return;
        }
        let chars: Vec<u16> = content.encode_utf16().collect();
        let mut frame = self.frame(x, y, w, h);
        let align = match align {
            Align::Left => DT_LEFT,
            Align::Center => DT_CENTER,
            Align::Right => DT_RIGHT,
        };
        unsafe {
            GdipFlush(self.g, FlushIntentionSync);
            let old = SelectObject(self.hdc, self.fonts.get(size) as HGDIOBJ);
            SetTextColor(self.hdc, colorref(color));
            DrawTextW(
                self.hdc,
                chars.as_ptr(),
                chars.len() as i32,
                &mut frame,
                align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            SelectObject(self.hdc, old);
        }
    }

    /// One line of fixed interface text in a box, centred vertically. It is meant to fit; when
    /// it does not, it is cut with an ellipsis and noted in `cut_texts`.
    /// Một dòng chữ cố định của giao diện trong khung, canh giữa theo chiều dọc. Chữ này phải vừa
    /// khung; nếu không vừa thì bị cắt bằng dấu ba chấm và được ghi vào `cut_texts`.
    pub fn text(
        &self,
        content: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: Size,
        color: Color,
        align: Align,
    ) {
        let px = |v: f32| (v * self.scale).round();
        if w <= 0.0 || px(self.text_width(content, size)) > px(x + w) - px(x) {
            self.cut.borrow_mut().push(content.to_string());
        }
        self.draw_text(content, x, y, w, h, size, color, align);
    }

    /// Text of unknown length (window titles, paths): cutting it is normal.
    /// Chữ không biết trước độ dài (tiêu đề cửa sổ, đường dẫn): bị cắt là chuyện thường.
    pub fn text_cut(
        &self,
        content: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: Size,
        color: Color,
        align: Align,
    ) {
        self.draw_text(content, x, y, w, h, size, color, align);
    }

    /// Fixed texts that were cut so far. / Các dòng chữ cố định đã bị cắt tính tới lúc này.
    #[cfg(test)]
    pub fn cut_texts(&self) -> Vec<String> {
        self.cut.borrow().clone()
    }

    /// Width of a line of text, in logical units. / Bề rộng của dòng chữ, theo đơn vị lô-gic.
    pub fn text_width(&self, content: &str, size: Size) -> f32 {
        let chars: Vec<u16> = content.encode_utf16().collect();
        let mut extent = SIZE { cx: 0, cy: 0 };
        unsafe {
            let old = SelectObject(self.hdc, self.fonts.get(size) as HGDIOBJ);
            GetTextExtentPoint32W(self.hdc, chars.as_ptr(), chars.len() as i32, &mut extent);
            SelectObject(self.hdc, old);
        }
        extent.cx as f32 / self.scale
    }

    /// Draw only inside this box until `unclip`. / Chỉ vẽ trong khung này cho tới khi gọi `unclip`.
    pub fn clip(&self, x: f32, y: f32, w: f32, h: f32) {
        let k = self.frame(x, y, w, h);
        unsafe {
            GdipSetClipRectI(
                self.g,
                k.left,
                k.top,
                k.right - k.left,
                k.bottom - k.top,
                CombineModeReplace,
            );
            SelectClipRgn(self.hdc, null_mut());
            IntersectClipRect(self.hdc, k.left, k.top, k.right, k.bottom);
        }
    }

    pub fn unclip(&self) {
        unsafe {
            GdipResetClip(self.g);
            SelectClipRgn(self.hdc, null_mut());
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        unsafe {
            GdipFlush(self.g, FlushIntentionSync);
            GdipDeleteGraphics(self.g);
        }
    }
}
