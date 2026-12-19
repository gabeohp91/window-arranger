@echo off
rem Build WindowArranger.exe with Rust (cargo). Needs the Rust toolchain: https://rustup.rs
rem Dung WindowArranger.exe bang Rust (cargo). Can bo cong cu Rust: https://rustup.rs
cd /d "%~dp0"
rem Optional output path, e.g. ..\..\3_DAU_RA\WindowArranger.exe / Duong xuat tuy chon
set "OUT=%~1"
if not defined OUT set "OUT=WindowArranger.exe"
cargo build --release -p app || exit /b 1
copy /y "target\release\WindowArranger.exe" "%OUT%" >nul || exit /b 1
echo OK: %OUT%
