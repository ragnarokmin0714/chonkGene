//! Windows: a layered window fed by `UpdateLayeredWindow`. Pixels with
//! alpha 0 let clicks through natively, so no hit-testing code is needed.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
    ReleaseDC, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GWL_EXSTYLE, GetClassNameW,
    GetCursorPos, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId,
    HWND_TOPMOST, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic, IsWindowVisible, LR_SHARED,
    LoadImageW, SM_CXICON, SM_CXSMICON, SPI_GETWORKAREA, SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, ULW_ALPHA, UpdateLayeredWindow, WM_SETICON,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// See [`crate::use_exe_icon`].
pub fn use_exe_icon(window: &dyn HasWindowHandle) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = h.hwnd.get() as HWND;
    // The icon build.rs embeds, under the resource id winresource gives it.
    let id = std::ptr::without_provenance::<u16>(1);
    // SAFETY: plain Win32 calls on a live window of this process. The icons
    // are loaded shared from this exe's own resources, so they stay valid for
    // the life of the process and are never destroyed by us.
    unsafe {
        let module = GetModuleHandleW(null());
        let dpi = GetDpiForWindow(hwnd);
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let px = GetSystemMetricsForDpi(metric, dpi);
            let icon = LoadImageW(module, id, IMAGE_ICON, px, px, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

/// Windows needs no shared connection; this keeps the API the same as X11.
pub struct Shared;

impl Shared {
    pub fn new() -> Result<Self, String> {
        Ok(Self)
    }

    pub fn describe(&self) -> String {
        "Windows layered windows".into()
    }

    /// Work area of the primary monitor: x, y, width, height.
    pub fn work_area(&self) -> Option<(i32, i32, i32, i32)> {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: SPI_GETWORKAREA writes one RECT to the pointer we pass.
        let ok =
            unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast::<c_void>(), 0) };
        (ok != 0).then(|| (r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    /// Every monitor's work area: x, y, width, height.
    pub fn work_areas(&self) -> Vec<(i32, i32, i32, i32)> {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
            // SAFETY: `data` is the `&mut Vec` passed to EnumDisplayMonitors
            // below, alive for the whole enumeration.
            let out = unsafe { &mut *(data as *mut Vec<(i32, i32, i32, i32)>) };
            // SAFETY: zeroed MONITORINFO is valid; cbSize is set before use.
            let mut info: MONITORINFO = unsafe { zeroed() };
            info.cbSize = size_of::<MONITORINFO>() as u32;
            // SAFETY: `m` comes from the enumeration; `info` is sized above.
            if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
                let r = info.rcWork;
                out.push((r.left, r.top, r.right - r.left, r.bottom - r.top));
            }
            1
        }
        let mut out: Vec<(i32, i32, i32, i32)> = Vec::new();
        // SAFETY: the callback only touches `out` through `data`, and the
        // enumeration finishes before `out` is used again.
        unsafe {
            EnumDisplayMonitors(null_mut(), null(), Some(each), (&raw mut out) as LPARAM);
        }
        if out.is_empty() {
            out.extend(self.work_area());
        }
        out
    }

    /// Windows on the current virtual desktop that pets may stand on, front
    /// to back, as they are seen (DWM's frame bounds, no invisible borders).
    /// Windows of this process (pets, bubbles, menus) are left out.
    pub fn windows(&self, _ours: &[u32]) -> Vec<crate::WinRect> {
        unsafe extern "system" fn each(w: HWND, data: LPARAM) -> i32 {
            // SAFETY: `data` is the `&mut Vec` passed to EnumWindows below,
            // alive for the whole enumeration.
            let out = unsafe { &mut *(data as *mut Vec<HWND>) };
            out.push(w);
            1
        }
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: as above; EnumWindows lists top-level windows in z-order,
        // front first.
        unsafe {
            EnumWindows(Some(each), (&raw mut all) as LPARAM);
        }
        // SAFETY: no arguments.
        let me = unsafe { GetCurrentProcessId() };
        all.into_iter().filter_map(|w| standable(w, me)).collect()
    }

    /// Is a mouse button held anywhere on screen? Polled, for closing menus
    /// on an outside click (no hooks, PLAN §6).
    pub fn button_down(&self) -> bool {
        // SAFETY: GetAsyncKeyState only reads key state; any virtual key is valid.
        let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        down(VK_LBUTTON) || down(VK_RBUTTON)
    }

    /// Seconds since the last keyboard or mouse input.
    pub fn idle_secs(&self) -> Option<f64> {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a properly sized LASTINPUTINFO.
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return None;
        }
        // SAFETY: no arguments; returns milliseconds since boot (wraps, hence wrapping_sub).
        let now = unsafe { GetTickCount() };
        Some(f64::from(now.wrapping_sub(info.dwTime)) / 1000.0)
    }

    /// Is a full-screen app, game or presentation in front?
    pub fn fullscreen_active(&self, _ours: &[u32]) -> bool {
        let mut state = 0;
        // SAFETY: writes one QUERY_USER_NOTIFICATION_STATE to `state`.
        if unsafe { SHQueryUserNotificationState(&mut state) } != 0 {
            return false;
        }
        matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
    }

    /// Global cursor position, polled (no input hooks, PLAN §6).
    pub fn cursor(&self) -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos writes one POINT to the pointer we pass.
        let ok = unsafe { GetCursorPos(&mut p) };
        (ok != 0).then_some((p.x, p.y))
    }
}

/// A top-level window pets may stand on, and where it is: shown, not
/// minimised, not cloaked (another virtual desktop, a suspended app), not a
/// tool window, with a title, not the desktop or the taskbar, not ours.
fn standable(w: HWND, me: u32) -> Option<crate::WinRect> {
    // SAFETY: every call below takes a window handle from EnumWindows (a
    // stale one only makes the call fail) and writes at most the sizes we
    // pass.
    unsafe {
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || GetWindowTextLengthW(w) == 0 {
            return None;
        }
        if GetWindowLongPtrW(w, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as isize != 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == me {
            return None;
        }
        let mut cloaked = 0u32;
        let hr = DwmGetWindowAttribute(
            w,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast::<c_void>(),
            size_of::<u32>() as u32,
        );
        if hr == 0 && cloaked != 0 {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(w, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let hr = DwmGetWindowAttribute(
            w,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut r).cast::<c_void>(),
            size_of::<RECT>() as u32,
        );
        if hr != 0 && GetWindowRect(w, &mut r) == 0 {
            return None;
        }
        let (wd, ht) = (r.right - r.left, r.bottom - r.top);
        (wd > 0 && ht > 0).then_some(crate::WinRect {
            id: w as usize as u64,
            x: r.left,
            y: r.top,
            w: wd,
            h: ht,
        })
    }
}

pub struct Presenter {
    hwnd: HWND,
    screen_dc: HDC,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
    /// Clicks always go through (see [`Presenter::set_ghost`]).
    ghost: bool,
}

/// See [`crate::bring_to_front`].
pub fn bring_to_front(window: &dyn HasWindowHandle) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = h.hwnd.get() as HWND;
    // SAFETY: plain Win32 calls on a live window of this process.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

/// See [`crate::allow_foreground`].
/// The user's double-click time (Control Panel › Mouse), kept between
/// 0.2 and 0.9 s so a stray setting cannot make taps unusable.
pub fn double_click_time() -> std::time::Duration {
    // SAFETY: GetDoubleClickTime takes nothing and returns milliseconds.
    let ms = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    std::time::Duration::from_millis(u64::from(ms).clamp(200, 900))
}

pub fn allow_foreground(pid: u32) {
    // SAFETY: takes a process id; fails harmlessly if we may not.
    unsafe {
        AllowSetForegroundWindow(pid);
    }
}

/// The extended styles a pet window needs: layered (per-pixel alpha and
/// click-through), a tool window (no taskbar button), never activated.
const PET_EX_STYLE: isize = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;

/// Put the pet styles back if something took them off. winit rewrites the
/// whole extended style from its own flags whenever one of them changes
/// (`set_cursor_hittest`, and showing or hiding the window, which is why
/// that goes through [`Presenter::set_visible`] instead), which drops
/// these: the window then stops being layered and shows as a plain empty
/// window.
///
/// # Safety
/// `hwnd` must be a live window handle.
unsafe fn restyle(hwnd: HWND, ghost: bool) {
    let want = if ghost {
        PET_EX_STYLE | WS_EX_TRANSPARENT as isize
    } else {
        PET_EX_STYLE
    };
    // SAFETY: reading and writing a live window's extended style.
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ex & want != want {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | want);
        }
    }
}

impl Presenter {
    /// Show or hide the window, a layered window all the while.
    ///
    /// Not winit's `set_visible`: that writes the extended style afresh
    /// from winit's own flags, so for a moment the window is not layered
    /// and Windows draws it as a plain window, a shadow round an empty
    /// box. Pet windows are made hidden (see [`crate::pet_window`]) and
    /// shown only through here. winit never hears of it, which is fine
    /// while nothing changes its flags once the window is up (none of
    /// our calls after that do: moving it and its cursor are not flags).
    pub fn set_visible(
        &mut self,
        _shared: &Shared,
        _window: &Window,
        visible: bool,
    ) -> Result<(), String> {
        // SAFETY: `hwnd` lives as long as the presenter.
        unsafe {
            if visible {
                // `set_cursor_hittest` (a toy the clicks go through) took
                // the tool-window and no-activate styles off.
                restyle(self.hwnd, self.ghost);
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            } else {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        // Its last picture again (a layered window with none yet shows
        // nothing at all: a window not drawn yet stays out of sight).
        if visible { self.blit() } else { Ok(()) }
    }

    /// Let every click through, wherever it lands (a toy that follows the
    /// cursor): a transparent window, kept so by `restyle`.
    pub fn set_ghost(&mut self, _shared: &Shared) -> Result<(), String> {
        self.ghost = true;
        // SAFETY: `hwnd` lives as long as the presenter.
        unsafe { restyle(self.hwnd, true) };
        Ok(())
    }

    pub fn new(_shared: &Shared, window: &Window) -> Result<Self, String> {
        let hwnd = match window.window_handle().map_err(|e| e.to_string())?.as_raw() {
            RawWindowHandle::Win32(h) => h.hwnd.get() as HWND,
            other => return Err(format!("not a Win32 window: {other:?}")),
        };
        let size = window.inner_size();
        let (width, height) = (size.width as i32, size.height as i32);
        // SAFETY: plain Win32 calls on a window and DCs we own; every handle is
        // checked before use and released in Drop.
        unsafe {
            restyle(hwnd, false);

            let screen_dc = GetDC(null_mut());
            let mem_dc = CreateCompatibleDC(screen_dc);
            if screen_dc.is_null() || mem_dc.is_null() {
                return Err("cannot create device contexts".into());
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down rows, same order as tiny-skia
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(mem_dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(null_mut(), screen_dc);
                return Err("cannot create the DIB section".into());
            }
            let old = SelectObject(mem_dc, bitmap);
            Ok(Self {
                hwnd,
                screen_dc,
                mem_dc,
                bitmap,
                old,
                bits: bits.cast(),
                width,
                height,
                ghost: false,
            })
        }
    }

    pub fn describe(&self) -> String {
        "layered window, premultiplied BGRA".into()
    }

    /// Put the window above every other topmost one (a speech bubble over
    /// its pet), without activating it.
    pub fn raise(&self, _shared: &Shared) -> Result<(), String> {
        // SAFETY: `hwnd` lives as long as the presenter.
        let ok = unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        if ok == 0 {
            // SAFETY: reads the calling thread's last-error value.
            return Err(format!("SetWindowPos failed (error {})", unsafe {
                GetLastError()
            }));
        }
        Ok(())
    }

    /// Only meaningful on X11; Windows tells full-screen apps apart itself.
    pub fn id(&self) -> u32 {
        0
    }

    pub fn present(&mut self, _shared: &Shared, pm: &Pixmap) -> Result<(), String> {
        let len = (self.width * self.height * 4) as usize;
        if pm.data().len() != len {
            return Err("pixmap size does not match the window".into());
        }
        // SAFETY: `hwnd` lives as long as the presenter.
        unsafe { restyle(self.hwnd, self.ghost) };
        // SAFETY: `bits` points at the DIB section's width × height × 4 bytes,
        // which live until Drop.
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        super::swizzle(pm.data(), dst);
        self.blit()
    }

    /// Show what the DIB section holds.
    fn blit(&self) -> Result<(), String> {
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all handles are valid for our lifetime; a null destination
        // point keeps the window where winit put it.
        let ok = unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                self.screen_dc,
                null(),
                &size,
                self.mem_dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            )
        };
        if ok == 0 {
            // SAFETY: reads the calling thread's last-error value.
            return Err(format!("UpdateLayeredWindow failed (error {})", unsafe {
                GetLastError()
            }));
        }
        Ok(())
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        // SAFETY: releases exactly what `new` created, in reverse order.
        unsafe {
            SelectObject(self.mem_dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.mem_dc);
            ReleaseDC(null_mut(), self.screen_dc);
        }
    }
}
