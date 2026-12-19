//! UI language: "auto" follows the Windows display language (Vietnamese -> vi, anything else -> en).
//! Ngôn ngữ giao diện: "auto" theo ngôn ngữ hiển thị của Windows (tiếng Việt -> vi, còn lại -> en).

use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    Auto,
    En,
    Vi,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Auto => "auto",
            Lang::En => "en",
            Lang::Vi => "vi",
        }
    }

    pub fn parse(s: &str) -> Lang {
        match s.trim() {
            "en" => Lang::En,
            "vi" => Lang::Vi,
            _ => Lang::Auto,
        }
    }
}

static VI: AtomicBool = AtomicBool::new(false);
/// `--lang=` on the command line wins until the user picks a language in Settings.
/// `--lang=` trên dòng lệnh được ưu tiên cho tới khi người dùng chọn ngôn ngữ trong Cài đặt.
static FORCED: AtomicBool = AtomicBool::new(false);

fn windows_is_vietnamese() -> bool {
    // Primary language id 0x2A = Vietnamese. / Mã ngôn ngữ chính 0x2A = tiếng Việt.
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x2A }
}

pub fn set(choice: Lang) {
    if FORCED.load(Ordering::Relaxed) {
        return;
    }
    VI.store(
        match choice {
            Lang::Vi => true,
            Lang::En => false,
            Lang::Auto => windows_is_vietnamese(),
        },
        Ordering::Relaxed,
    );
}

pub fn force(vi: bool) {
    VI.store(vi, Ordering::Relaxed);
    FORCED.store(true, Ordering::Relaxed);
}

pub fn release() {
    FORCED.store(false, Ordering::Relaxed);
}

pub fn is_vi() -> bool {
    VI.load(Ordering::Relaxed)
}

/// The language is one switch for the whole process: tests that change it take this lock so they
/// do not run at the same time.
/// Ngôn ngữ là một công tắc chung cho cả tiến trình: bài thử nào đổi ngôn ngữ thì giữ khoá này để
/// không chạy cùng lúc với bài khác.
#[cfg(test)]
pub fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Pick the text for the current language. / Chọn chuỗi theo ngôn ngữ hiện tại.
pub fn t(en: &'static str, vi: &'static str) -> &'static str {
    if is_vi() {
        vi
    } else {
        en
    }
}
