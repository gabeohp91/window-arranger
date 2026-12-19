//! Embed the icon, the manifest (DPI awareness) and the version info into WindowArranger.exe.
//! Nhúng biểu tượng, manifest (nhận biết DPI) và thông tin phiên bản vào WindowArranger.exe.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../resources/WindowArranger.ico");
    println!("cargo:rerun-if-changed=../resources/WindowArranger.manifest");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // The icon is drawn by the app itself (`WindowArranger.exe --export-icon`); skipped on the very first build.
    // Biểu tượng do chính ứng dụng vẽ (`WindowArranger.exe --export-icon`); lần dựng đầu tiên chưa có thì bỏ qua.
    if Path::new("../resources/WindowArranger.ico").exists() {
        res.set_icon("../resources/WindowArranger.ico");
    }
    res.set_manifest_file("../resources/WindowArranger.manifest");
    res.set("ProductName", "Window Arranger");
    res.set(
        "FileDescription",
        "Window Arranger - automatic window tiling / Tự động sắp xếp cửa sổ",
    );
    res.set("CompanyName", "Nguyễn Duy Tùng (duytung.vn)");
    res.set(
        "LegalCopyright",
        "(©) Nguyễn Duy Tùng — duytung.vn. MIT License.",
    );
    res.set("OriginalFilename", "WindowArranger.exe");
    res.set("InternalName", "WindowArranger");
    res.set_language(0x0409);
    res.compile().expect("cannot embed the Windows resources");
}
