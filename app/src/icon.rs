//! The icon, drawn in code: a rounded plate with one tall tile and two small ones. Used for the
//! tray, the window, and to export the .ico embedded in the exe.
//! Biểu tượng, vẽ bằng mã: một tấm bo góc có một ô cao và hai ô nhỏ. Dùng cho khay, cửa sổ, và để
//! xuất tệp .ico nhúng vào exe.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

/// Plate colour (red, green, blue): auto mode on / off. / Màu tấm nền: đang bật / tắt tự động.
pub const ON: [u8; 3] = [0, 120, 212];
pub const OFF: [u8; 3] = [86, 96, 110];

/// Square image, 4 bytes per pixel (B, G, R, A), top row first.
/// Ảnh vuông, mỗi điểm 4 byte (B, G, R, A), hàng trên cùng trước.
pub struct Image {
    pub size: i32,
    pub px: Vec<u8>,
}

/// Is the point inside the rounded rectangle? / Điểm có nằm trong hình chữ nhật bo góc không?
fn inside(px: f32, py: f32, r: (f32, f32, f32, f32), radius: f32) -> bool {
    let (x0, y0, x1, y1) = r;
    if px < x0 || px > x1 || py < y0 || py > y1 {
        return false;
    }
    let dx = (x0 + radius - px).max(px - (x1 - radius)).max(0.0);
    let dy = (y0 + radius - py).max(py - (y1 - radius)).max(0.0);
    dx * dx + dy * dy <= radius * radius
}

pub fn render(size: i32, on: bool) -> Image {
    let s = size as f32;
    let plate = if on { ON } else { OFF };
    // (left, top, right, bottom, whiteness) as fractions of the size.
    // (trái, trên, phải, dưới, độ trắng) theo phần của kích thước.
    let tiles = [
        (0.19, 0.21, 0.50, 0.79, 1.0f32),
        (0.57, 0.21, 0.81, 0.47, 0.80),
        (0.57, 0.53, 0.81, 0.79, 0.80),
    ];
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            // 4x4 samples per pixel for smooth edges. / Lấy mẫu 4x4 mỗi điểm để mép mượt.
            let (mut sum, mut covered) = ([0.0f32; 3], 0);
            for j in 0..4 {
                for i in 0..4 {
                    let sx = x as f32 + (i as f32 + 0.5) / 4.0;
                    let sy = y as f32 + (j as f32 + 0.5) / 4.0;
                    if !inside(sx, sy, (0.0, 0.0, s, s), s * 0.22) {
                        continue;
                    }
                    covered += 1;
                    let white = tiles
                        .iter()
                        .find(|t| inside(sx, sy, (t.0 * s, t.1 * s, t.2 * s, t.3 * s), s * 0.045))
                        .map(|t| t.4)
                        .unwrap_or(0.0);
                    for (c, total) in sum.iter_mut().enumerate() {
                        *total += plate[c] as f32 * (1.0 - white) + 255.0 * white;
                    }
                }
            }
            let avg = |c: usize| {
                if covered == 0 {
                    0
                } else {
                    (sum[c] / covered as f32).round() as u8
                }
            };
            px.extend_from_slice(&[avg(2), avg(1), avg(0), (covered * 255 / 16) as u8]);
        }
    }
    Image { size, px }
}

fn header(size: i32) -> BITMAPINFO {
    let mut bmi: BITMAPINFO = unsafe { zeroed() };
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size;
    bmi.bmiHeader.biHeight = -size;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB as _;
    bmi
}

/// Make an HICON. The caller owns it (DestroyIcon). / Tạo HICON. Nơi gọi giữ và huỷ (DestroyIcon).
pub fn make_hicon(image: &Image) -> HICON {
    unsafe {
        let bmi = header(image.size);
        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(image.px.as_ptr(), bits as *mut u8, image.px.len());
        let mask = CreateBitmap(image.size, image.size, 1, 1, null());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

/// Pack several sizes into the bytes of one .ico file (each size a 32-bit BMP).
/// Đóng gói nhiều cỡ ảnh thành nội dung một tệp .ico (mỗi cỡ là một ảnh BMP 32 bit).
pub fn pack_ico(images: &[Image]) -> Vec<u8> {
    let mut head = Vec::new();
    let mut body = Vec::new();
    head.extend_from_slice(&[0, 0, 1, 0]);
    head.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let first = 6 + 16 * images.len();
    for image in images {
        let k = image.size as usize;
        let mask_row = k.div_ceil(32) * 4;
        let mut block = Vec::with_capacity(40 + k * k * 4 + mask_row * k);
        block.extend_from_slice(&40u32.to_le_bytes());
        block.extend_from_slice(&(k as i32).to_le_bytes());
        block.extend_from_slice(&(2 * k as i32).to_le_bytes());
        block.extend_from_slice(&1u16.to_le_bytes());
        block.extend_from_slice(&32u16.to_le_bytes());
        block.extend_from_slice(&[0u8; 24]);
        for row in (0..k).rev() {
            block.extend_from_slice(&image.px[row * k * 4..(row + 1) * k * 4]);
        }
        block.resize(block.len() + mask_row * k, 0);

        head.push(if k >= 256 { 0 } else { k as u8 });
        head.push(if k >= 256 { 0 } else { k as u8 });
        head.extend_from_slice(&[0, 0]);
        head.extend_from_slice(&1u16.to_le_bytes());
        head.extend_from_slice(&32u16.to_le_bytes());
        head.extend_from_slice(&(block.len() as u32).to_le_bytes());
        head.extend_from_slice(&((first + body.len()) as u32).to_le_bytes());
        body.extend_from_slice(&block);
    }
    head.extend_from_slice(&body);
    head
}

/// `WindowArranger.exe --export-icon <folder>`: write the app icon and the two tray icons.
/// `WindowArranger.exe --export-icon <thư mục>`: ghi biểu tượng ứng dụng và hai biểu tượng khay.
pub fn export(folder: &str) -> std::io::Result<()> {
    let folder = std::path::Path::new(folder);
    std::fs::create_dir_all(folder)?;
    let many = |sizes: &[i32], on: bool| -> Vec<Image> { sizes.iter().map(|&k| render(k, on)).collect() };
    std::fs::write(
        folder.join("WindowArranger.ico"),
        pack_ico(&many(&[16, 20, 24, 32, 48, 64, 128], true)),
    )?;
    std::fs::write(
        folder.join("tray_on.ico"),
        pack_ico(&many(&[16, 24, 32, 64], true)),
    )?;
    std::fs::write(
        folder.join("tray_off.ico"),
        pack_ico(&many(&[16, 24, 32, 64], false)),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_clear_and_tiles_are_white() {
        let image = render(32, true);
        assert_eq!(image.px.len(), 32 * 32 * 4);
        let at = |x: usize, y: usize| &image.px[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
        assert_eq!(at(0, 0)[3], 0);
        // Left edge, mid height: solid plate colour. / Sát mép trái, giữa chiều cao: màu nền, đặc.
        assert_eq!(at(1, 16), &[ON[2], ON[1], ON[0], 255]);
        // Inside the tall tile: white. / Trong ô cao: trắng.
        assert_eq!(at(11, 16), &[255, 255, 255, 255]);
        // Between the two right tiles: plate colour. / Giữa hai ô bên phải: màu nền.
        assert_eq!(at(22, 16), &[ON[2], ON[1], ON[0], 255]);
        let off = render(16, false);
        assert_eq!(&off.px[(8 * 16 + 1) * 4..(8 * 16 + 1) * 4 + 3], &[OFF[2], OFF[1], OFF[0]]);
    }

    #[test]
    fn ico_file_has_the_right_structure() {
        let ico = pack_ico(&[render(16, true), render(32, false)]);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap()) as usize;
        let (size1, at1) = (u32_at(6 + 8), u32_at(6 + 12));
        let (size2, at2) = (u32_at(22 + 8), u32_at(22 + 12));
        assert_eq!(at1, 6 + 32);
        assert_eq!(size1, 40 + 16 * 16 * 4 + 4 * 16);
        assert_eq!(at2, at1 + size1);
        assert_eq!(at2 + size2, ico.len());
    }
}
