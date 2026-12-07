//! OS integration for chonkGene (docs/PLAN.md §3.2, §3.5): transparent,
//! always-on-top pet windows that let clicks through their transparent
//! pixels, plus the work area and cursor position.
//!
//! Windows: layered windows fed by `UpdateLayeredWindow`. Linux: X11 (also
//! under XWayland) with an ARGB visual and an XShape input region.

pub mod audio;
pub mod autostart;
pub mod hotkey;
pub mod menu_entry;
pub mod tray;

#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
pub use x11::{Presenter, Shared};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Presenter, Shared};

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("chonkGene supports Linux and Windows");

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::EventLoopBuilder;
use winit::window::{Window, WindowAttributes, WindowLevel};

/// A window pets may stand on, as seen on screen, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinRect {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Gives a window of ours the icon embedded in the exe, picked by Windows at
/// the title-bar and Alt-Tab sizes for the window's DPI. Elsewhere the
/// toolkit sets the window icon itself, so this does nothing.
pub fn use_exe_icon(window: &dyn winit::raw_window_handle::HasWindowHandle) {
    #[cfg(windows)]
    windows::use_exe_icon(window);
    #[cfg(not(windows))]
    let _ = window;
}

/// v1 speaks X11 on Linux, XWayland included (PLAN §0).
pub fn configure_event_loop<T>(builder: &mut EventLoopBuilder<T>) {
    #[cfg(target_os = "linux")]
    winit::platform::x11::EventLoopBuilderExtX11::with_x11(builder);
    #[cfg(not(target_os = "linux"))]
    let _ = builder;
}

/// Attributes for a frameless, always-on-top pet window of `size` pixels.
///
/// Made hidden: show it with `Presenter::set_visible`, never winit's.
/// Shown at once, winit on Windows puts a new window up at the system's
/// default size and place before it sizes and moves it, and it is not
/// layered yet: for a frame, a shadow round a big empty box over the top
/// left of the screen (the speech bubble at the pond in Roger's clip of
/// 2026-12-07).
pub fn pet_window(size: (u32, u32), pos: (i32, i32), title: &str) -> WindowAttributes {
    let attrs = Window::default_attributes()
        .with_visible(false)
        .with_title(title)
        .with_decorations(false)
        .with_resizable(false)
        .with_inner_size(PhysicalSize::new(size.0, size.1))
        .with_position(PhysicalPosition::new(pos.0, pos.1))
        .with_window_level(WindowLevel::AlwaysOnTop);
    #[cfg(target_os = "linux")]
    let attrs = {
        use winit::platform::x11::WindowAttributesExtX11;
        // An ARGB visual is only chosen for transparent windows; override-
        // redirect keeps the window manager from framing or moving it.
        attrs.with_transparent(true).with_override_redirect(true)
    };
    #[cfg(windows)]
    let attrs = {
        use winit::platform::windows::WindowAttributesExtWindows;
        // Transparency comes from WS_EX_LAYERED in the presenter.
        attrs.with_skip_taskbar(true)
    };
    attrs
}

/// Bring one of our own windows (the settings window) to the front,
/// restoring it first if it was minimised. Windows only: elsewhere the
/// toolkit's own restore is all there is.
pub fn bring_to_front(window: &dyn winit::raw_window_handle::HasWindowHandle) {
    #[cfg(windows)]
    windows::bring_to_front(window);
    #[cfg(not(windows))]
    let _ = window;
}

/// Let process `pid` take the foreground next (Windows only): only the
/// process that got the last input may hand that on, which is us when a
/// pet's menu was just clicked.
pub fn allow_foreground(pid: u32) {
    #[cfg(windows)]
    windows::allow_foreground(pid);
    #[cfg(not(windows))]
    let _ = pid;
}

/// Two clicks this close together are a double-click: the system's own
/// setting on Windows, 0.4 s elsewhere (X11 has no one setting for it).
pub fn double_click_time() -> std::time::Duration {
    #[cfg(windows)]
    {
        windows::double_click_time()
    }
    #[cfg(not(windows))]
    {
        std::time::Duration::from_millis(400)
    }
}

/// tiny-skia stores premultiplied RGBA; both platforms take premultiplied BGRA.
fn swizzle(src: &[u8], dst: &mut [u8]) {
    let (src, _) = src.as_chunks::<4>();
    let (dst, _) = dst.as_chunks_mut::<4>();
    for (s, d) in src.iter().zip(dst) {
        *d = [s[2], s[1], s[0], s[3]];
    }
}
