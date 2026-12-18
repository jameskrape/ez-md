//! What the app reads from the system's own settings, at start and when the
//! window gains focus (never polled): the animation setting (R-O1 rule 8) and
//! the text size (R-O1 rule 9).

/// Whether Windows lets apps animate their content ("Animation effects" in
/// Settings, `SPI_GETCLIENTAREAANIMATION`); `None` where it cannot be read.
#[cfg(windows)]
pub fn animations() -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut on: windows_sys::core::BOOL = 1;
    // SAFETY: the call writes one BOOL into `on`, which outlives it.
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    (ok != 0).then_some(on != 0)
}

#[cfg(not(windows))]
pub fn animations() -> Option<bool> {
    None
}

/// The Windows text size ("Text size" in Settings, Accessibility), as a
/// factor: `TextScaleFactor` under HKCUSoftwareMicrosoftAccessibility, a
/// percentage from 100 to 225, absent at 100. `None` when it cannot be read.
#[cfg(windows)]
pub fn text_scale() -> Option<f32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (
        wide(r"Software\Microsoft\Accessibility"),
        wide("TextScaleFactor"),
    );
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: both names are NUL-terminated and outlive the call, which writes
    // at most `size` bytes into `value`.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    // 2 is ERROR_FILE_NOT_FOUND: the size was never changed, so it is 100%.
    match err {
        0 => Some(scale_from(Some(value))),
        2 => Some(scale_from(None)),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn text_scale() -> Option<f32> {
    None
}

/// A `TextScaleFactor` percentage as a factor, held to Windows' 100 to 225.
#[cfg(any(windows, test))]
fn scale_from(percent: Option<u32>) -> f32 {
    percent.unwrap_or(100).clamp(100, 225) as f32 / 100.0
}

/// egui's zoom factor: the `zoom` setting, times the text size when followed.
pub fn zoom_for(zoom: f32, follow: bool, scale: f32) -> f32 {
    if follow { zoom * scale } else { zoom }
}

static TEXT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);

/// The text size last read (1.0 until read, or where it cannot be).
pub fn scale() -> f32 {
    f32::from_bits(TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed))
}

/// Rereads the system settings the app follows.
pub fn refresh() {
    crate::settings::set_os_motion(animations().unwrap_or(true));
    let s = text_scale().unwrap_or(1.0);
    TEXT_SCALE.store(s.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// A background run's windows (R-E9) become tool windows, which Alt+Tab
/// does not list, so nobody can switch to a window they cannot see (review
/// 04 N16; hiding the taskbar button alone leaves it in Alt+Tab).
#[cfg(windows)]
pub fn hide_from_switcher() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowThreadProcessId, SetWindowLongPtrW,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    unsafe extern "system" fn each(
        hwnd: *mut std::ffi::c_void,
        pid: isize,
    ) -> windows_sys::core::BOOL {
        let mut owner = 0u32;
        // SAFETY: `hwnd` comes from EnumWindows; only this process's own
        // windows have their style changed.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == pid as u32 {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
                let tool = (ex | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
                // Only on a change: setting the style sends the window messages.
                if tool != ex {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, tool as isize);
                }
            }
        }
        1
    }
    // SAFETY: `each` matches WNDENUMPROC and keeps nothing past the call.
    unsafe { EnumWindows(Some(each), std::process::id() as isize) };
}

#[cfg(not(windows))]
pub fn hide_from_switcher() {}

#[cfg(test)]
mod tests {
    /// Review 04 N16: every top-level window of this process becomes a tool
    /// window. The test window is never shown, so nothing on screen changes.
    #[cfg(windows)]
    #[test]
    fn background_windows_leave_alt_tab() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_APPWINDOW,
            WS_EX_TOOLWINDOW, WS_POPUP,
        };
        let class: Vec<u16> = "STATIC".encode_utf16().chain([0]).collect();
        // SAFETY: a hidden popup of a system class, destroyed below.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                class.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        super::hide_from_switcher();
        // SAFETY: `hwnd` is the live window made above.
        let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        unsafe { DestroyWindow(hwnd) };
        assert!(ex & WS_EX_TOOLWINDOW != 0, "not a tool window: {ex:#x}");
        assert!(ex & WS_EX_APPWINDOW == 0, "still an app window: {ex:#x}");
    }

    /// The animation setting reads on Windows (its value is the machine's).
    #[cfg(windows)]
    #[test]
    fn the_windows_animation_setting_reads() {
        assert!(super::animations().is_some());
    }

    /// R-O1 rule 9: the Windows text size (100% to 225%) multiplies the zoom
    /// while `follow_os_text_scale` is on.
    #[test]
    fn the_text_size_multiplies_the_zoom() {
        use super::{scale_from, zoom_for};
        assert_eq!(scale_from(None), 1.0, "unset is 100%");
        assert_eq!(scale_from(Some(150)), 1.5);
        assert_eq!(scale_from(Some(225)), 2.25);
        assert_eq!(scale_from(Some(900)), 2.25, "out of range is clamped");
        assert_eq!(scale_from(Some(10)), 1.0);
        assert_eq!(zoom_for(1.0, true, 1.5), 1.5);
        assert!((zoom_for(1.2, true, 1.5) - 1.8).abs() < 1e-6);
        assert_eq!(zoom_for(1.2, false, 1.5), 1.2);
    }

    /// The text size reads through windows-sys alone (the spike).
    #[cfg(windows)]
    #[test]
    fn the_windows_text_size_reads() {
        let s = super::text_scale().expect("registry read failed");
        assert!((1.0..=2.25).contains(&s), "{s}");
    }
}
