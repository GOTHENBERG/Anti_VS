//! Left-button camera gestures. The press owns a single surface until release/cancel.
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use macroquad::{miniquad, prelude::*};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PointerFrame {
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub cursor: Vec2,
    pub origin: Option<Vec2>,
}

// A click followed by motion can fit in one rendered frame. Macroquad's mouse_position
// then points at the destination, not the control that received the click.
#[derive(Default)]
struct Press {
    pos: Option<Vec2>,
    lost_focus: bool,
}

impl miniquad::EventHandler for Press {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn mouse_button_down_event(&mut self, button: MouseButton, x: f32, y: f32) {
        if button == MouseButton::Left {
            self.pos = Some(vec2(x, y));
            self.lost_focus = false;
        }
    }
    fn window_minimized_event(&mut self) {
        self.lost_focus = true;
        self.pos = None;
    }
}

thread_local! {
    // One subscriber per game window thread; drain even on menu / waiting frames.
    static EVENTS: usize = macroquad::input::utils::register_input_subscriber();
    static HUD_PRESS: Cell<Option<Vec2>> = const { Cell::new(None) };
}

pub(crate) fn hud_mouse() -> (f32, f32) {
    HUD_PRESS
        .get()
        .map(Into::into)
        .unwrap_or_else(mouse_position)
}

impl PointerFrame {
    pub fn poll() -> Self {
        let mut press = Press::default();
        EVENTS.with(|&id| macroquad::input::utils::repeat_all_miniquad_input(&mut press, id));
        let cursor = Vec2::from(mouse_position());
        let pressed = is_mouse_button_pressed(MouseButton::Left) && !press.lost_focus;
        let origin = pressed.then(|| {
            press
                .pos
                .map_or(cursor, |pos| pos / miniquad::window::dpi_scale())
        });
        HUD_PRESS.set(origin);
        let down = is_mouse_button_down(MouseButton::Left) && !press.lost_focus;
        #[cfg(windows)]
        let down = down && win::primary_held();
        Self {
            pressed,
            down,
            released: is_mouse_button_released(MouseButton::Left),
            cursor,
            origin,
        }
    }
}

#[derive(Default, Debug)]
enum Owner {
    #[default]
    None,
    Field(Vec2),
    Minimap(Rect),
}

pub(crate) fn clamp_camera(pos: Vec2) -> Vec2 {
    let margin = Vec2::splat(200.0);
    pos.clamp(margin, vec2(MAP_WIDTH, MAP_HEIGHT) - margin)
}

fn map_pos(map: Rect, cursor: Vec2) -> Vec2 {
    let uv = (cursor - map.point()) / vec2(map.w, map.h);
    clamp_camera(uv.clamp(Vec2::ZERO, Vec2::ONE) * vec2(MAP_WIDTH, MAP_HEIGHT))
}

#[derive(Default, Debug)]
pub(crate) struct CameraDrag {
    owner: Owner,
    #[cfg(all(windows, not(test)))]
    capture: Option<win::Capture>,
}

impl CameraDrag {
    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    pub fn cancel_field(&mut self) {
        if matches!(self.owner, Owner::Field(_)) {
            self.cancel();
        }
    }

    /// HUD hover only blocks a new field press. A held press never changes owners.
    pub fn update(
        &mut self,
        input: PointerFrame,
        minimap: Option<Rect>,
        allow_pan: bool,
        center: Vec2,
        zoom: f32,
    ) -> Option<Vec2> {
        if input.pressed {
            self.cancel();
            let start = input.origin.unwrap_or(input.cursor);
            let map = minimap.filter(|map| map.contains(start));
            if !input.down {
                // A quick click (down + up in one frame) must still move the camera once.
                return map.map(|map| map_pos(map, start));
            }
            self.owner = if let Some(map) = map {
                Owner::Minimap(map)
            } else if allow_pan {
                Owner::Field(start)
            } else {
                return None;
            };
            #[cfg(all(windows, not(test)))]
            {
                self.capture = win::Capture::take();
            }
        } else if !input.down || input.released {
            self.cancel();
            return None;
        }
        if matches!(self.owner, Owner::None) {
            return None;
        }
        #[cfg(all(windows, not(test)))]
        if !self.capture.as_ref().is_some_and(win::Capture::ours) {
            // Another control took capture or the window received WM_CANCELMODE.
            self.cancel();
            return None;
        }
        match &mut self.owner {
            Owner::Field(previous) => {
                let delta = input.cursor - *previous;
                *previous = input.cursor;
                Some(clamp_camera(center - delta / zoom))
            }
            Owner::Minimap(map) if Some(*map) == minimap => Some(map_pos(*map, input.cursor)),
            _ => {
                self.cancel();
                None
            }
        }
    }
}

#[cfg(windows)]
mod win {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
        fn GetFocus() -> isize;
        fn GetCapture() -> isize;
        fn SetCapture(hwnd: isize) -> isize;
        fn ReleaseCapture() -> i32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetSystemMetrics(index: i32) -> i32;
    }

    pub fn primary_held() -> bool {
        const SM_SWAPBUTTON: i32 = 23;
        const VK_LBUTTON: i32 = 1;
        const VK_RBUTTON: i32 = 2;
        // SAFETY: all three HWND queries are local to the calling window thread.
        // Consult only the physical primary button, while Macroquad reports it down
        // and our window is focused. Covers a lost UP even before capture starts.
        unsafe {
            let active = GetActiveWindow();
            if active == 0 || active != GetFocus() {
                return false;
            }
            let primary = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
                VK_RBUTTON
            } else {
                VK_LBUTTON
            };
            GetAsyncKeyState(primary) < 0
        }
    }

    #[derive(Debug)]
    pub(super) struct Capture(isize);

    impl Capture {
        pub fn take() -> Option<Self> {
            // SAFETY: called from the window thread on an actual camera press.
            // Never steal another control's capture. SetCapture routes mouse
            // messages to our window without clipping or warping the cursor.
            unsafe {
                let hwnd = GetActiveWindow();
                if hwnd == 0 || hwnd != GetFocus() || GetCapture() != 0 {
                    return None;
                }
                SetCapture(hwnd);
                (GetCapture() == hwnd).then_some(Self(hwnd))
            }
        }

        pub fn ours(&self) -> bool {
            // SAFETY: compare opaque handles; the OS owns the window.
            unsafe { GetCapture() == self.0 && GetFocus() == self.0 }
        }
    }

    impl Drop for Capture {
        fn drop(&mut self) {
            // SAFETY: release only the capture acquired on this same thread.
            unsafe {
                if GetCapture() == self.0 {
                    ReleaseCapture();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ui::{director_minimap_rect, minimap_target};

    const CENTER: Vec2 = vec2(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5);
    const FIELD: Vec2 = vec2(600., 345.);
    const MAP: Rect = Rect::new(20., 578., 185., 124.);

    fn hold(cursor: Vec2) -> PointerFrame {
        PointerFrame {
            down: true,
            cursor,
            ..Default::default()
        }
    }

    fn press(cursor: Vec2) -> PointerFrame {
        PointerFrame {
            pressed: true,
            origin: Some(cursor),
            ..hold(cursor)
        }
    }

    fn step(drag: &mut CameraDrag, frame: PointerFrame, field: bool) -> Option<Vec2> {
        drag.update(frame, Some(MAP), field, CENTER, 0.5)
    }

    #[test]
    fn press_not_previous_hover_anchors_field_and_zoom_scales_motion() {
        let mut drag = CameraDrag::default();
        assert_eq!(step(&mut drag, press(FIELD), true), Some(CENTER));
        let delta = vec2(11., -8.);
        assert_eq!(
            step(&mut drag, hold(FIELD + delta), true),
            Some(CENTER - delta * 2.)
        );
        assert_eq!(step(&mut drag, hold(FIELD + delta), true), Some(CENTER));
    }

    #[test]
    fn minimap_hold_tracks_both_axes_clamps_and_returns() {
        let mut drag = CameraDrag::default();
        let a = MAP.point() + MAP.size() * 0.25;
        let b = MAP.point() + MAP.size() * 0.75;
        assert_eq!(step(&mut drag, press(a), false), Some(CENTER * 0.5));
        assert_eq!(step(&mut drag, hold(b), false), Some(CENTER * 1.5));
        assert_eq!(
            step(&mut drag, hold(vec2(-30., 1500.)), true),
            Some(vec2(200., MAP_HEIGHT - 200.))
        );
        assert_eq!(
            step(&mut drag, hold(FIELD), true),
            Some(vec2(MAP_WIDTH - 200., 200.))
        );
        assert_eq!(step(&mut drag, hold(a), false), Some(CENTER * 0.5));
        let released = PointerFrame {
            released: true,
            cursor: b,
            ..Default::default()
        };
        assert_eq!(step(&mut drag, released, true), None);
        assert_eq!(step(&mut drag, hold(b), false), None);
    }

    #[test]
    fn lost_up_or_focus_cancels_without_a_jump_or_rearming_on_reentry() {
        for start in [FIELD, MAP.point()] {
            let mut drag = CameraDrag::default();
            assert!(step(&mut drag, press(start), true).is_some());
            // The OS has seen an UP, but the game has no released edge.
            assert_eq!(step(&mut drag, PointerFrame::default(), true), None);
            assert_eq!(step(&mut drag, hold(vec2(999., 333.)), true), None);
            assert_eq!(step(&mut drag, press(FIELD), true), Some(CENTER));
            drag.cancel(); // modal, scene handoff, pause, etc.
            assert_eq!(step(&mut drag, hold(FIELD + Vec2::X), true), None);
        }
    }

    #[test]
    fn hud_cannot_become_pan_or_minimap_and_field_cannot_become_minimap() {
        let mut drag = CameraDrag::default();
        let card = vec2(350., 645.);
        assert_eq!(step(&mut drag, press(card), false), None);
        assert_eq!(step(&mut drag, hold(FIELD), true), None);
        assert_eq!(step(&mut drag, hold(MAP.point()), false), None);
        assert_eq!(step(&mut drag, press(FIELD), true), Some(CENTER));
        assert_eq!(
            step(&mut drag, hold(MAP.point()), false),
            Some(CENTER - (MAP.point() - FIELD) * 2.)
        );
        drag.cancel_field();
        assert_eq!(step(&mut drag, hold(FIELD), false), None);
        assert!(step(&mut drag, press(MAP.point()), false).is_some());
        drag.cancel_field();
        assert!(step(&mut drag, hold(MAP.point()), false).is_some());
    }

    #[test]
    fn press_and_motion_in_one_frame_start_on_the_pressed_surface() {
        let mut drag = CameraDrag::default();
        let mut p = press(vec2(360., 625.));
        p.cursor = MAP.point();
        assert_eq!(step(&mut drag, p, false), None);
        let mut m = press(MAP.point());
        m.cursor = FIELD;
        assert_eq!(
            step(&mut drag, m, false),
            Some(vec2(MAP_WIDTH - 200., 200.))
        );
        m.released = true;
        m.down = false;
        assert_eq!(step(&mut drag, m, false), Some(Vec2::splat(200.)));
        assert_eq!(step(&mut drag, hold(FIELD), true), None);
    }

    #[test]
    fn new_press_after_up_in_same_frame_owns_a_fresh_anchor() {
        let mut drag = CameraDrag::default();
        assert!(step(&mut drag, press(MAP.point()), false).is_some());
        let p = PointerFrame {
            released: true,
            ..press(FIELD)
        };
        assert_eq!(step(&mut drag, p, true), Some(CENTER));
        assert_eq!(
            step(&mut drag, hold(FIELD + Vec2::X), true),
            Some(CENTER - 2. * Vec2::X)
        );
    }

    #[test]
    fn compact_layout_and_boss_waypoints_use_different_regions() {
        assert_eq!(director_minimap_rect(vec2(1280., 720.)), MAP);
        let small = vec2(768., 432.);
        let rect = director_minimap_rect(small);
        let pos = rect.point() + 0.5 * rect.size();
        assert!((rect.y - 155.2).abs() < 0.01);
        assert!((map_pos(rect, pos) - CENTER).length() < 0.01);
        assert_eq!(minimap_target(small, pos), None);
        assert_eq!(minimap_target(small, vec2(112.5, 352.)), Some(CENTER));
        let mut drag = CameraDrag::default();
        assert!(
            drag.update(press(pos), Some(rect), false, CENTER, 1.)
                .is_some()
        );
        assert_eq!(drag.update(hold(pos), None, true, CENTER, 1.), None);
        assert_eq!(drag.update(hold(pos), Some(rect), false, CENTER, 1.), None);
    }

    #[test]
    fn native_event_order_keeps_last_press_and_abandons_deactivated_press() {
        use miniquad::EventHandler;
        let mut events = Press::default();
        events.mouse_button_down_event(MouseButton::Left, 25., 53.);
        events.mouse_motion_event(37., 65.);
        assert_eq!(events.pos, Some(vec2(25., 53.)));
        events.window_minimized_event();
        assert!(events.lost_focus && events.pos.is_none());
        events.mouse_button_down_event(MouseButton::Right, 27., 83.);
        assert!(events.pos.is_none());
        events.mouse_button_down_event(MouseButton::Left, 27., 53.);
        assert!(!events.lost_focus);
        assert_eq!(events.pos, Some(vec2(27., 53.)));
    }
}
