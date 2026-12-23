//! A pet's window really comes up. Made hidden so Windows never shows it
//! half made, it was unmapped again by winit on X11 the moment it was
//! mapped, and no pet was ever seen on Linux (2026-12-07 to 2026-12-23);
//! frame dumps do not tell. Needs an X server: skipped without one (CI runs
//! it under `xvfb-run`).
#![cfg(target_os = "linux")]

use std::time::{Duration, Instant};

use chonkgene_platform::{Presenter, Shared, pet_window};
use tiny_skia::{Color, Pixmap};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::x11::EventLoopBuilderExtX11;
use winit::window::{Window, WindowId};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConnectionExt as _, MapState};

/// Long enough for the server's events to have come round.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Shows {
    window: Option<(Window, Presenter, Shared)>,
    since: Option<Instant>,
    /// Shown, hidden, shown again: the state after each.
    seen: Vec<MapState>,
}

fn map_state(id: u32) -> MapState {
    let (conn, _) = x11rb::connect(None).unwrap();
    let state = conn.get_window_attributes(id).unwrap().reply().unwrap();
    conn.flush().unwrap();
    state.map_state
}

impl ApplicationHandler for Shows {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let window = el
            .create_window(pet_window((120, 90), (40, 40), "shown"))
            .unwrap();
        let shared = Shared::new().unwrap();
        let mut presenter = Presenter::new(&shared, &window).unwrap();
        let mut pm = Pixmap::new(120, 90).unwrap();
        pm.fill(Color::from_rgba8(240, 180, 60, 255));
        presenter.present(&shared, &pm).unwrap();
        presenter.set_visible(&shared, &window, true).unwrap();
        self.window = Some((window, presenter, shared));
        self.since = Some(Instant::now());
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(ControlFlow::wait_duration(Duration::from_millis(20)));
        let Some((window, presenter, shared)) = &mut self.window else {
            return;
        };
        if self.since.is_none_or(|t| t.elapsed() < SETTLE) {
            return;
        }
        self.seen.push(map_state(presenter.id()));
        if self.seen.len() == 3 {
            el.exit();
            return;
        }
        let show = self.seen.len() == 2;
        presenter.set_visible(shared, window, show).unwrap();
        self.since = Some(Instant::now());
    }
}

#[test]
fn a_pet_window_shown_stays_shown() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("no X server: skipped");
        return;
    }
    let el = EventLoop::builder()
        .with_x11()
        .with_any_thread(true)
        .build()
        .unwrap();
    let mut shows = Shows::default();
    el.run_app(&mut shows).unwrap();
    assert_eq!(
        shows.seen,
        [MapState::VIEWABLE, MapState::UNMAPPED, MapState::VIEWABLE]
    );
}
