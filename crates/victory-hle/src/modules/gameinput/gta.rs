//! Belobug-style keyboard and mouse to GameInput pad translation.
//! The upstream renderer and its native mouse path are unchanged when disabled.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowInfo, GetWindowThreadProcessId, PostMessageW, WINDOWINFO};

use super::{A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP, VIEW, X, Y};

pub(super) const BUTTONS: [(u8, u32); 26] = [
    (0x1B, MENU), (b'P', MENU), (b'V', VIEW),
    (0xA0, A), (0xA1, A), (0x0D, A),
    (0x20, X), (b'X', X), (b'R', B), (0x08, B),
    (b'F', Y), (0x09, LEFT_SHOULDER), (b'Q', RIGHT_SHOULDER),
    (0xA2, LEFT_STICK), (0xA3, LEFT_STICK),
    (b'C', RIGHT_STICK), (0x14, RIGHT_STICK), (b'H', RIGHT_STICK),
    (b'E', RIGHT), (0x27, RIGHT), (0x26, UP), (b'M', UP),
    (0x28, DOWN), (b'Z', DOWN), (0x25, LEFT), (b'G', LEFT),
];

static LOCKED: AtomicBool = AtomicBool::new(false);

pub(crate) fn enabled() -> bool {
    static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("VICTORY_KBM_GTA").is_some_and(|v| v == "1"));
    *ON
}

pub(crate) fn cursor_locked() -> bool { LOCKED.load(Ordering::Acquire) }

fn sensitivity() -> f32 {
    static VALUE: LazyLock<f32> = LazyLock::new(|| std::env::var("VICTORY_MOUSE_SENS")
        .ok().and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0));
    *VALUE
}

fn invert_y() -> bool { std::env::var_os("VICTORY_MOUSE_INVERT_Y").is_some_and(|v| v == "1") }

fn pressed(key: i32) -> bool {
    // SAFETY: GetAsyncKeyState reads the host's current key state.
    unsafe { GetAsyncKeyState(key) < 0 }
}

fn foreground_window() -> Option<HWND> {
    let mut process = 0;
    // SAFETY: both calls query the foreground window and its owner.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() { return None; }
        GetWindowThreadProcessId(hwnd, &mut process);
        (process == GetCurrentProcessId()).then_some(hwnd)
    }
}

fn cursor_in_client(hwnd: HWND) -> bool {
    let mut point = POINT::default();
    let mut info = WINDOWINFO { cbSize: std::mem::size_of::<WINDOWINFO>() as u32, ..Default::default() };
    // SAFETY: both outputs are initialized and hwnd is our foreground window.
    unsafe {
        GetCursorPos(&mut point) != 0 && GetWindowInfo(hwnd, &mut info) != 0 &&
            (info.rcClient.left..info.rcClient.right).contains(&point.x) &&
            (info.rcClient.top..info.rcClient.bottom).contains(&point.y)
    }
}

#[derive(Default)]
struct Look { x: f32, y: f32 }

impl Look {
    fn step(&mut self, dx: i64, dy: i64, dt: Duration) -> (f32, f32) {
        // Treat each cursor delta as a velocity. The old per-poll impulse and
        // 18 ms half-life made quick direction changes feel delayed, and its
        // gain changed when the poll thread missed a wake-up.
        let secs = dt.as_secs_f32().clamp(0.001, 0.05);
        let keep = (-secs / 0.004).exp();
        let scale = 0.05 * sensitivity() * (0.008 / secs);
        let sign = if invert_y() { 1.0 } else { -1.0 };
        self.x = (self.x * keep + dx as f32 * scale * (1.0 - keep)).clamp(-1.0, 1.0);
        self.y = (self.y * keep + dy as f32 * scale * sign * (1.0 - keep)).clamp(-1.0, 1.0);
        if dx == 0 && self.x.abs() < 0.01 { self.x = 0.0; }
        if dy == 0 && self.y.abs() < 0.01 { self.y = 0.0; }
        (self.x, self.y)
    }
}

#[derive(Default)]
pub(super) struct HostMouse {
    locked: bool,
    toggle_down: bool,
    previous_buttons: [bool; 3],
    captured_buttons: [bool; 3],
    last_poll: Option<Instant>,
    look: Look,
}

impl HostMouse {
    fn set_locked(&mut self, locked: bool, hwnd: Option<HWND>) {
        if self.locked == locked { return; }
        self.locked = locked;
        LOCKED.store(locked, Ordering::Release);
        self.look = Look::default();
        self.captured_buttons = [false; 3];
        if let Some(hwnd) = hwnd {
            // SAFETY: the window procedure handles cursor clipping on its own thread.
            unsafe { PostMessageW(hwnd, crate::modules::lifecycle::WM_GTA_CAPTURE, 0, 0); }
        }
    }

    pub(super) fn pad(&mut self, active: bool) -> PadState {
        let hwnd = foreground_window();
        let menu_open = victory_gpu::SETTINGS_MENU_OPEN.load(Ordering::Relaxed);
        if !enabled() || !active || menu_open || hwnd.is_none() {
            self.set_locked(false, hwnd);
            self.toggle_down = false;
            self.last_poll = None;
            self.previous_buttons = [false; 3];
            return PadState::default();
        }
        let toggle = pressed(0x71) || pressed(0xC0); // F2 or backtick
        if toggle && !self.toggle_down { self.set_locked(!self.locked, hwnd); }
        self.toggle_down = toggle;
        if self.locked && (pressed(0x1B) || pressed(i32::from(b'P'))) {
            self.set_locked(false, hwnd);
        }
        let now = Instant::now();
        let dt = self.last_poll.replace(now).map_or(Duration::from_millis(8), |last| now.saturating_duration_since(last));
        let (dx, dy) = if self.locked { crate::modules::lifecycle::captured_mouse_delta().unwrap_or((0, 0)) } else { (0, 0) };
        let (right_x, right_y) = if self.locked { self.look.step(dx, dy, dt) } else { (0.0, 0.0) };
        let down = [pressed(0x01), pressed(0x02), pressed(0x04)];
        let eligible = self.locked || hwnd.is_some_and(cursor_in_client);
        for i in 0..3 {
            if !down[i] { self.captured_buttons[i] = false; }
            else if !self.previous_buttons[i] && eligible { self.captured_buttons[i] = true; }
            self.previous_buttons[i] = down[i];
        }
        PadState {
            right_x, right_y,
            right_trigger: if self.captured_buttons[0] { 1.0 } else { 0.0 },
            left_trigger: if self.captured_buttons[1] { 1.0 } else { 0.0 },
            buttons: if self.captured_buttons[2] { RIGHT_STICK } else { 0 },
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn belobug_button_map_has_expected_actions() {
        let action = |key| BUTTONS.iter().find(|(k, _)| *k == key).map(|(_, action)| *action);
        assert_eq!(action(b'F'), Some(Y));
        assert_eq!(action(b'Q'), Some(RIGHT_SHOULDER));
        assert_eq!(action(0x09), Some(LEFT_SHOULDER));
        assert_eq!(action(b'E'), Some(RIGHT));
    }
    #[test]
    fn mouse_stick_responds_and_releases_quickly() {
        let mut look = Look::default();
        let period = Duration::from_millis(8);
        let (right, up) = look.step(20, -10, period);
        assert!(right > 0.3 && up > 0.15);
        for _ in 0..5 { look.step(0, 0, period); }
        assert!(look.x < right * 0.25);
    }
    #[test]
    fn mouse_stick_has_similar_speed_at_different_poll_intervals() {
        let mut fast = Look::default();
        let mut slow = Look::default();
        for _ in 0..12 { fast.step(2, 0, Duration::from_millis(4)); }
        for _ in 0..6 { slow.step(4, 0, Duration::from_millis(8)); }
        assert!((fast.x - slow.x).abs() < 0.02);
        let before = fast.x;
        fast.step(-2, 0, Duration::from_millis(4));
        assert!(fast.x < before * 0.5);
    }
}
