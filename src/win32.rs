use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::HWND as WIN_HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_EXTENDED_FRAME_BOUNDS,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GW_HWNDPREV, GWL_EXSTYLE, GWLP_WNDPROC, GetWindow,
    GetWindowLongPtrW, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT,
    HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW, SetWindowLongPtrW,
    SetWindowPos, WM_DESTROY, WM_NCLBUTTONDOWN, WM_SIZE, WM_WINDOWPOSCHANGED, WNDPROC,
    WS_EX_TOOLWINDOW,
};

const SIZE_MINIMIZED: usize = 1;

static FOOTER_HWND: AtomicIsize = AtomicIsize::new(0);
static FOOTER_HEIGHT_PX: AtomicIsize = AtomicIsize::new(68);
static PREV_MAIN_WNDPROC: AtomicIsize = AtomicIsize::new(0);

/// Configures a window so Desktop Mate's window scanner detects its top edge:
/// - Clears `WS_EX_TOOLWINDOW`
/// - Disables Windows 11 rounded corners (`DWMWCP_DONOTROUND`)
/// - Hides DWM's default border
pub fn configure_window_for_desktop_mate(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;

    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = ex_style & !(WS_EX_TOOLWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        let corner_pref: u32 = DWMWCP_DONOTROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner_pref as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let border_color: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            &border_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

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
}

/// Links `footer_hwnd` to `main_hwnd` WITHOUT setting `GWLP_HWNDPARENT` (so Desktop Mate
/// sees `footer_hwnd` as a normal unowned top-level window), while hiding `footer_hwnd`
/// from the Taskbar via `ITaskbarList::DeleteTab`.
pub fn link_footer_to_main(main_hwnd: isize, footer_hwnd: isize, footer_height_px: i32) {
    if main_hwnd == 0 || footer_hwnd == 0 {
        return;
    }
    FOOTER_HWND.store(footer_hwnd, Ordering::SeqCst);
    FOOTER_HEIGHT_PX.store(footer_height_px.max(36) as isize, Ordering::SeqCst);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(taskbar) =
            CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
            && taskbar.HrInit().is_ok()
        {
            let _ = taskbar.DeleteTab(WIN_HWND(footer_hwnd as *mut _));
        }

        sync_footer_to_main(main_hwnd as HWND);

        let prev = SetWindowLongPtrW(
            main_hwnd as HWND,
            GWLP_WNDPROC,
            main_subclass_proc as *const () as isize,
        );
        PREV_MAIN_WNDPROC.store(prev, Ordering::SeqCst);
    }
}

pub fn update_footer_height(main_hwnd: isize, footer_height_px: i32) {
    FOOTER_HEIGHT_PX.store(footer_height_px.max(36) as isize, Ordering::SeqCst);
    if main_hwnd != 0 {
        unsafe { sync_footer_to_main(main_hwnd as HWND) };
    }
}

/// Returns the combined visible bounding box of MainWindow + ExifFooter,
/// optionally expanded to include Desktop Mate sitting on top/bottom edges.
pub fn get_capture_rect(main_hwnd: isize, pad_x: i32, pad_top: i32, pad_bottom: i32) -> Option<RECT> {
    if main_hwnd == 0 {
        return None;
    }
    let main_vis = unsafe { get_visible_rect(main_hwnd as HWND) }?;
    let footer = FOOTER_HWND.load(Ordering::SeqCst) as HWND;
    let bottom = if !footer.is_null() {
        unsafe { get_visible_rect(footer) }
            .map(|r| r.bottom)
            .unwrap_or(main_vis.bottom)
    } else {
        main_vis.bottom
    };

    Some(RECT {
        left: main_vis.left - pad_x,
        top: main_vis.top - pad_top,
        right: main_vis.right + pad_x,
        bottom: bottom + pad_bottom,
    })
}

unsafe fn get_visible_rect(hwnd: HWND) -> Option<RECT> {
    let mut ext: RECT = unsafe { std::mem::zeroed() };
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut ext as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr == 0 {
        return Some(ext);
    }
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
        Some(rect)
    } else {
        None
    }
}

unsafe fn sync_footer_to_main(main_hwnd: HWND) {
    let footer = FOOTER_HWND.load(Ordering::SeqCst) as HWND;
    if footer.is_null() || main_hwnd.is_null() {
        return;
    }
    let Some(main_vis) = (unsafe { get_visible_rect(main_hwnd) }) else {
        return;
    };

    let mut f_rect: RECT = unsafe { std::mem::zeroed() };
    let _ = unsafe { GetWindowRect(footer, &mut f_rect) };
    let f_vis = unsafe { get_visible_rect(footer) }.unwrap_or(f_rect);

    let pad_left = f_vis.left - f_rect.left;
    let pad_top = f_vis.top - f_rect.top;
    let pad_right = f_rect.right - f_vis.right;
    let pad_bottom = f_rect.bottom - f_vis.bottom;

    let vis_w = (main_vis.right - main_vis.left).max(100);
    let vis_h = FOOTER_HEIGHT_PX.load(Ordering::SeqCst) as i32;

    let target_x = main_vis.left - pad_left;
    let target_y = main_vis.bottom - pad_top - 1;
    let target_w = vis_w + pad_left + pad_right;
    let target_h = vis_h + pad_top + pad_bottom;

    unsafe {
        // Keep footer's Z-order stable (SWP_NOZORDER) so Desktop Mate doesn't un-sit.
        // Only if main_hwnd jumped in front of footer, place main_hwnd right behind footer.
        SetWindowPos(
            footer,
            std::ptr::null_mut(),
            target_x,
            target_y,
            target_w,
            target_h,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        if GetWindow(main_hwnd, GW_HWNDPREV) != footer {
            SetWindowPos(
                main_hwnd,
                footer,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

unsafe extern "system" fn main_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGED {
        unsafe { sync_footer_to_main(hwnd) };
    } else if msg == WM_SIZE && wparam == SIZE_MINIMIZED {
        let footer = FOOTER_HWND.load(Ordering::SeqCst) as HWND;
        if !footer.is_null() {
            unsafe {
                SetWindowPos(
                    footer,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                );
            }
        }
    } else if msg == WM_DESTROY {
        let footer = FOOTER_HWND.swap(0, Ordering::SeqCst) as HWND;
        if !footer.is_null() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(footer);
            }
        }
    }

    let prev = PREV_MAIN_WNDPROC.load(Ordering::SeqCst);
    if prev != 0 {
        let proc: WNDPROC = unsafe { std::mem::transmute(prev) };
        unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

/// Starts a native Win32 window drag from anywhere inside the client area.
pub fn start_window_drag(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        ReleaseCapture();
        SendMessageW(hwnd as HWND, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0 as LPARAM);
    }
}

/// Starts a native Win32 window resize from a border/corner direction string.
pub fn start_window_resize(hwnd: isize, direction: &str) {
    if hwnd == 0 {
        return;
    }
    let hit = match direction {
        "n" => HTTOP,
        "s" => HTBOTTOM,
        "w" => HTLEFT,
        "e" => HTRIGHT,
        "nw" => HTTOPLEFT,
        "ne" => HTTOPRIGHT,
        "sw" => HTBOTTOMLEFT,
        "se" => HTBOTTOMRIGHT,
        _ => return,
    };
    unsafe {
        ReleaseCapture();
        SendMessageW(hwnd as HWND, WM_NCLBUTTONDOWN, hit as WPARAM, 0 as LPARAM);
    }
}
