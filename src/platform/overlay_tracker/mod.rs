#[cfg(test)]
mod tests;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible,
};

#[cfg(not(windows))]
pub type HWND = *mut std::ffi::c_void;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoKWindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayGeometry {
    pub pos_x: f32,
    pub pos_y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayPhysicalGeometry {
    pub pos_x: i32,
    pub pos_y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayVisibilityAction {
    Show,
    Hide,
}

pub fn determine_overlay_visibility_action(
    overlay_enabled: bool,
    mode: crate::model::OverlayDisplayMode,
    rok_window_found: bool,
    rok_is_active_and_visible: bool,
) -> OverlayVisibilityAction {
    if overlay_enabled && mode != crate::model::OverlayDisplayMode::Hidden && rok_window_found && rok_is_active_and_visible {
        OverlayVisibilityAction::Show
    } else {
        OverlayVisibilityAction::Hide
    }
}

fn estimate_mini_hud_rows(width: f32, config: &crate::model::OverlayConfig) -> usize {
    let inner_w = (width - 12.0).max(1.0);
    let est_chip_w = 34.0 + config.font_size * 9.5;
    let chips_per_row = ((inner_w + 4.0) / (est_chip_w + 4.0)).floor().max(1.0) as usize;

    let pinned_count = config.pinned_items.len();
    if pinned_count == 0 {
        return 1;
    }

    let today_runs_w = 28.0 + config.font_size * 12.5;
    let rows = if today_runs_w + 4.0 + est_chip_w <= inner_w {
        let remaining_after_row1 = pinned_count.saturating_sub(chips_per_row.saturating_sub(1));
        1 + remaining_after_row1.div_ceil(chips_per_row)
    } else {
        1 + pinned_count.div_ceil(chips_per_row)
    };
    rows.clamp(1, 16)
}

fn estimate_mini_hud_content_height(width: f32, config: &crate::model::OverlayConfig) -> f32 {
    let est_rows = estimate_mini_hud_rows(width, config);
    let chip_h = (config.font_size * 1.2 + 12.0).max(24.0);
    est_rows as f32 * chip_h + (est_rows.saturating_sub(1)) as f32 * 4.0
}

fn estimate_cards_content_height(config: &crate::model::OverlayConfig) -> f32 {
    // Matches OverlayView.tsx: CommanderCardPair (52px) / PvP 30px badge + 2 text lines + py-2 (16px) = 68px min,
    // plus space-y-1 (4px * 4 = 16px) between 5 cards.
    let card_height = (config.font_size * 3.4 + 32.0).max(68.0);
    card_height * 5.0 + 16.0
}

pub fn calculate_overlay_geometry(
    bounds: &RoKWindowBounds,
    config: &crate::model::OverlayConfig,
    scale_factor: f32,
) -> OverlayGeometry {
    let scale = if scale_factor <= 0.0 { 1.0 } else { scale_factor };
    let w = config.width.clamp(180.0, 750.0);
    let (width, height) = match config.mode {
        crate::model::OverlayDisplayMode::MiniHud => {
            let base_h = (config.font_size * 2.4 + 8.0).clamp(32.0, 44.0);
            let content_h = estimate_mini_hud_content_height(w, config);
            let h = (content_h + 8.0).max(base_h).ceil();
            (w, h)
        }
        crate::model::OverlayDisplayMode::Cards => {
            // Outer p-1.5 adds 12px vertical padding + 4px safety margin.
            let est_height = (estimate_cards_content_height(config) + 16.0).ceil();
            (w, est_height)
        }
        crate::model::OverlayDisplayMode::Combined => {
            let mini_h = estimate_mini_hud_content_height(w, config);
            let cards_h = estimate_cards_content_height(config);
            // Outer p-1.5 (12px) + flex gap-1 (4px) + 6px safety margin.
            let total_h = (12.0 + mini_h + 4.0 + cards_h + 6.0).ceil();
            (w, total_h)
        }
        crate::model::OverlayDisplayMode::Hidden => (w, 30.0),
    };

    let max_allowed_h = ((bounds.height as f32 - 20.0 * scale) / scale).max(28.0);
    let clamped_height = height.min(max_allowed_h);

    let min_x = bounds.x as f32 / scale;
    let max_x = ((bounds.x as f32 + bounds.width as f32) / scale - width - 8.0).max(min_x);
    let raw_pos_x = min_x + config.offset_x.max(0.0);
    let pos_x = raw_pos_x.clamp(min_x, max_x);

    let min_y = bounds.y as f32 / scale;
    let max_y = ((bounds.y as f32 + bounds.height as f32) / scale - clamped_height - 8.0).max(min_y);
    let raw_pos_y = min_y + config.offset_y.max(0.0);
    let pos_y = raw_pos_y.clamp(min_y, max_y);

    OverlayGeometry {
        pos_x,
        pos_y,
        width,
        height: clamped_height,
    }
}

pub fn calculate_overlay_physical_geometry(
    bounds: &RoKWindowBounds,
    config: &crate::model::OverlayConfig,
    scale_factor: f32,
) -> OverlayPhysicalGeometry {
    let scale = if scale_factor <= 0.0 { 1.0 } else { scale_factor };
    let logical = calculate_overlay_geometry(bounds, config, scale);
    let phys_w = (logical.width * scale).round().max(1.0) as u32;
    let phys_h = (logical.height * scale).round().max(1.0) as u32;
    let pad = (8.0 * scale).round() as i32;

    let min_x = bounds.x;
    let max_x = (bounds.x + bounds.width as i32 - phys_w as i32 - pad).max(min_x);
    let raw_x = bounds.x + (config.offset_x.max(0.0) * scale).round() as i32;
    let pos_x = raw_x.clamp(min_x, max_x);

    let min_y = bounds.y;
    let max_y = (bounds.y + bounds.height as i32 - phys_h as i32 - pad).max(min_y);
    let raw_y = bounds.y + (config.offset_y.max(0.0) * scale).round() as i32;
    let pos_y = raw_y.clamp(min_y, max_y);

    OverlayPhysicalGeometry {
        pos_x,
        pos_y,
        width: phys_w,
        height: phys_h,
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn get_window_dpi_scale(hwnd: HWND) -> f32 {
    #[cfg(windows)]
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn GetDpiForWindow(hwnd: HWND) -> u32;
        }
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 {
            (dpi as f32) / 96.0
        } else {
            1.0
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        1.0
    }
}

pub fn is_rok_window_title(title: &str) -> bool {
    let t = title.trim();
    if !t.contains("Rise of Kingdoms") {
        return false;
    }
    let lower = t.to_lowercase();
    !(lower.contains("chrome")
        || lower.contains("edge")
        || lower.contains("firefox")
        || lower.contains("loot watcher")
        || lower.contains("loots watcher")
        || lower.contains("explorer")
        || lower.contains("visual studio")
        || lower.contains("code"))
}

#[cfg(windows)]
pub fn get_process_exe_path(pid: u32) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok != 0 && len > 0 {
            Some(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
        } else {
            None
        }
    }
}

pub fn find_rok_window() -> Option<HWND> {
    #[cfg(windows)]
    unsafe {
        struct SearchData {
            own_pid: u32,
            found_hwnd: Option<HWND>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let data = &mut *(lparam as *mut SearchData);
            let mut proc_id = 0;
            GetWindowThreadProcessId(hwnd, &mut proc_id);
            if proc_id == data.own_pid || proc_id == 0 {
                return 1;
            }

            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }

            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if is_rok_window_title(&title) {
                    // Authenticate game process executable name
                    if let Some(path) = get_process_exe_path(proc_id) {
                        let fname = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_ascii_lowercase())
                            .unwrap_or_default();
                        if matches!(fname.as_str(), "mass.exe" | "rise of kingdoms.exe" | "riseofkingdoms.exe") {
                            data.found_hwnd = Some(hwnd);
                            return 0;
                        }
                    }
                    // Not genuine game binary or could not verify process; keep searching
                    return 1;
                }
            }
            1
        }

        let mut data = SearchData {
            own_pid: std::process::id(),
            found_hwnd: None,
        };

        EnumWindows(Some(enum_proc), &mut data as *mut _ as LPARAM);
        data.found_hwnd
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_rok_active_and_visible(hwnd: HWND) -> bool {
    is_rok_active_and_visible_with_overlay(hwnd, None)
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_rok_active_and_visible_with_overlay(hwnd: HWND, overlay_hwnd: Option<HWND>) -> bool {
    #[cfg(windows)]
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return true;
        }
        let mut rok_pid = 0;
        GetWindowThreadProcessId(hwnd, &mut rok_pid);
        let mut fg_pid = 0;
        GetWindowThreadProcessId(fg, &mut fg_pid);
        if rok_pid != 0 && fg_pid == rok_pid {
            return true;
        }
        // If foreground is the overlay window itself or any of its child controls/render host,
        // we are still visually on top of RoK. Do not treat RoK as inactive!
        if let Some(ov) = overlay_hwnd {
            if fg == ov || windows_sys::Win32::UI::WindowsAndMessaging::IsChild(ov, fg) != 0 {
                return true;
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, overlay_hwnd);
        false
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn get_rok_window_bounds(hwnd: HWND) -> Option<RoKWindowBounds> {
    #[cfg(windows)]
    unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) != 0 {
            let w = (rect.right - rect.left).max(0) as u32;
            let h = (rect.bottom - rect.top).max(0) as u32;
            Some(RoKWindowBounds {
                x: rect.left,
                y: rect.top,
                width: w,
                height: h,
            })
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

pub fn compute_window_extended_style(current_style: isize) -> isize {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        };
        current_style
            | WS_EX_TRANSPARENT as isize
            | WS_EX_LAYERED as isize
            | WS_EX_TOOLWINDOW as isize
            | WS_EX_TOPMOST as isize
            | WS_EX_NOACTIVATE as isize
    }
    #[cfg(not(windows))]
    {
        current_style
            | 0x00000020
            | 0x00080000
            | 0x00000080
            | 0x00000008
            | 0x08000000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayeredWindowParams {
    pub cr_key: u32,
    pub b_alpha: u8,
    pub flags: u32,
}

pub fn compute_layered_window_params(opacity: f32) -> LayeredWindowParams {
    if opacity <= 0.01 {
        LayeredWindowParams {
            cr_key: 0x00000000,
            b_alpha: 255,
            flags: 1,
        }
    } else {
        let alpha = (160.0 + opacity.clamp(0.0, 1.0) * 95.0).round() as u8;
        LayeredWindowParams {
            cr_key: 0x00000000,
            b_alpha: alpha,
            flags: 1 | 2,
        }
    }
}

pub fn compute_webview_overlay_extended_style(current_style: isize) -> isize {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT,
        };
        (current_style & !(WS_EX_APPWINDOW as isize))
            | WS_EX_TRANSPARENT as isize
            | WS_EX_LAYERED as isize
            | WS_EX_TOOLWINDOW as isize
            | WS_EX_TOPMOST as isize
            | WS_EX_NOACTIVATE as isize
    }
    #[cfg(not(windows))]
    {
        (current_style & !0x00040000)
            | 0x00000020
            | 0x00080000
            | 0x00000080
            | 0x00000008
            | 0x08000000
    }
}

#[cfg(windows)]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn apply_webview_click_through_styles(hwnd: HWND) {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumChildWindows, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE,
            SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
        };
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let target_style = compute_webview_overlay_extended_style(ex_style);

        if ex_style != target_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, target_style);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        unsafe extern "system" fn enum_child(child: HWND, _: LPARAM) -> BOOL {
            let c_style = GetWindowLongPtrW(child, GWL_EXSTYLE);
            let c_target = c_style | WS_EX_TRANSPARENT as isize | WS_EX_NOACTIVATE as isize;
            if c_style != c_target {
                SetWindowLongPtrW(child, GWL_EXSTYLE, c_target);
            }
            1
        }
        EnumChildWindows(hwnd, Some(enum_child), 0);
    }
}

#[cfg(not(windows))]
pub fn apply_webview_click_through_styles(_hwnd: HWND) {}

#[cfg(windows)]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn apply_click_through_styles(hwnd: HWND, opacity: f32) {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
            GWL_EXSTYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        };
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let target_style = compute_window_extended_style(ex_style);
        if ex_style != target_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, target_style);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        let params = compute_layered_window_params(opacity);
        SetLayeredWindowAttributes(hwnd, params.cr_key, params.b_alpha, params.flags);
    }
}

#[cfg(not(windows))]
pub fn apply_click_through_styles(_hwnd: HWND, _opacity: f32) {}

#[cfg(windows)]
pub struct OverlayHotkeyGuard {
    thread_id: u32,
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
}

#[cfg(windows)]
impl Drop for OverlayHotkeyGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                self.thread_id,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
pub struct OverlayHotkeyGuard;

pub fn start_overlay_hotkey_listener(
    notify_tx: std::sync::mpsc::Sender<()>,
) -> Option<OverlayHotkeyGuard> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_SHIFT,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT,
        };

        let (stop_tx, _stop_rx) = std::sync::mpsc::channel::<()>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Option<u32>>();

        let spawn_res = std::thread::Builder::new()
            .name("rok-overlay-hotkey".to_string())
            .spawn(move || {
                let thread_id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };

                unsafe {
                    let mut msg: MSG = std::mem::zeroed();
                    PeekMessageW(&mut msg, 0 as _, 0, 0, PM_NOREMOVE);
                }

                let reg_ok = unsafe {
                    RegisterHotKey(0 as _, 0x9001, MOD_CONTROL | MOD_SHIFT, 0x48)
                };

                if reg_ok == 0 {
                    let _ = ready_tx.send(None);
                    return;
                }

                let _ = ready_tx.send(Some(thread_id));

                unsafe {
                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
                        if msg.message == WM_HOTKEY && msg.wParam == 0x9001 {
                            let _ = notify_tx.send(());
                        } else if msg.message == WM_QUIT {
                            break;
                        }
                    }
                    UnregisterHotKey(0 as _, 0x9001);
                }
            });

        if spawn_res.is_err() {
            return None;
        }

        match ready_rx.recv() {
            Ok(Some(thread_id)) => Some(OverlayHotkeyGuard {
                thread_id,
                stop_tx: Some(stop_tx),
            }),
            _ => None,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = notify_tx;
        None
    }
}
