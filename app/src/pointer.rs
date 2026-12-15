//! The rail's window is wider than what it draws, and outside the drawn
//! rail it lets clicks through; a click-through window gets no mouse
//! events, so the pointer is tracked here instead: about 30 checks a
//! second, a few microseconds each, nothing redrawn unless something
//! changes. Each check: hover over the rail or its popover (closing the
//! popover when the pointer leaves), click-through, auto-hide, and, about
//! once a second, settings.json changes and what mods asked for.

use super::*;

/// How often the pointer is checked.
const TICK: Duration = Duration::from_millis(33);
/// Chores (settings, mods' requests) every this many checks: about a second.
const CHORES_EVERY: u32 = 30;
/// Auto-hide: how close to the screen's edge brings the rail in, how long
/// away sends it back, and how much of the slide each check does.
const EDGE: f32 = 3.;
const AWAY: Duration = Duration::from_millis(500);
const SLIDE_STEP: f32 = 0.25;

/// Starts tracking the pointer for the rail's window, until it closes.
pub(crate) fn track(handle: gpui::WindowHandle<Rail>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut tick: u32 = 0;
        loop {
            cx.background_executor().timer(TICK).await;
            tick += 1;
            let chores = tick % CHORES_EVERY == 0;
            if handle.update(cx, |rail, window, cx| rail.check(chores, window, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}

impl Rail {
    /// One check (see the module's comment).
    fn check(&mut self, chores: bool, window: &mut Window, cx: &mut Context<Self>) {
        // About once a second: settings.json edited?
        if chores && settings::changed() {
            self.reload_settings(cx);
        }
        // The screen changed (its resolution, when screen sharing starts or
        // ends; the Dock): the rail is placed on it again.
        if chores {
            let screen = pin::screen_frames(window);
            if screen.is_some() && screen != self.screen_seen {
                if self.screen_seen.is_some() {
                    eprintln!("managr: the screen changed; placing the rail again");
                    self.reposition = true;
                    cx.notify();
                }
                self.screen_seen = screen;
            }
        }
        // An app came to the front: its finished signals are seen.
        if chores {
            let front = pin::frontmost_bundle();
            if front != self.front_app {
                if let Some(app) = &front {
                    crate::bus::settle(app);
                }
                self.front_app = front;
            }
        }
        // Signals changed: badges and popovers redraw.
        let bus = crate::bus::version();
        if bus != self.bus_seen {
            self.bus_seen = bus;
            cx.notify();
        }
        // What mods asked Managr to do (the Preferences item).
        for request in mods::take_requests() {
            match request {
                mods::Request::Preferences => self.run(&items::Do::OpenPreferences, cx),
                mods::Request::OpenTile(name) => self.run(&items::Do::OpenTile(name), cx),
                mods::Request::Quit => cx.quit(),
            }
        }
        // In window points, from where the window is now (it moves
        // when the rail changes sides).
        let origin = window.bounds().origin;
        let x = (pin::mouse_x() - origin.x.as_f32() as f64) as f32;
        // Measured from the main display's top, read live: it
        // changes when the resolution or the displays do.
        let full_height = cx.primary_display().map(|d| d.bounds().size.height.as_f32() as f64).unwrap_or(900.);
        let y = (pin::mouse_y_from_top(full_height) - origin.y.as_f32() as f64) as f32;
        let (rail_x, rail_y, rail_w, rail_h) = self.rect(window.viewport_size());
        let in_rail = (rail_x..rail_x + rail_w).contains(&x) && (rail_y..rail_y + rail_h).contains(&y);
        // The popover, widened back to the rail and a little up and
        // down, so a diagonal move toward it doesn't close it.
        let in_popover = self.popover.is_some()
            && self.popover_bounds.get().is_some_and(|b| {
                let (bx, by, bw, bh) = (b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32());
                if self.at_bottom {
                    // Above the rail, down to it.
                    return (bx - 48.0..bx + bw + 48.0).contains(&x) && (by..rail_y + 1.0).contains(&y);
                }
                let (from, to) = if self.right { (bx, rail_x + 1.0) } else { (rail_x + rail_w - 1.0, bx + bw) };
                (from..to).contains(&x) && (by - 48.0..by + bh + 48.0).contains(&y)
            });
        // While dragging, the window keeps the pointer: letting go
        // outside the rail must come back here.
        let over = in_rail || in_popover || cx.has_active_drag();
        // Auto-hide: the pointer at the screen's edge, along the
        // rail's stretch, brings it in; half a second away sends
        // it back. It moves a quarter of the way each check.
        if self.autohide {
            let win = window.viewport_size();
            let (sx, sy, sw, sh) = self.shown_rect(win);
            let at_edge = if self.at_bottom {
                y >= win.height.as_f32() - EDGE && (sx..sx + sw).contains(&x)
            } else if self.right {
                x >= win.width.as_f32() - EDGE && (sy..sy + sh).contains(&y)
            } else {
                x <= EDGE - 1. && (sy..sy + sh).contains(&y)
            };
            if at_edge || over {
                self.revealing = true;
                self.away_since = None;
            } else if self.revealing {
                let since = *self.away_since.get_or_insert_with(std::time::Instant::now);
                if since.elapsed() >= AWAY {
                    self.revealing = false;
                    self.close_popover();
                }
            }
            let goal = if self.revealing { 1. } else { 0. };
            if self.reveal != goal {
                self.reveal = if self.revealing { (self.reveal + SLIDE_STEP).min(1.) } else { (self.reveal - SLIDE_STEP).max(0.) };
                cx.notify();
            }
        }
        if !over && (self.popover.is_some() || self.pending.is_some()) {
            self.close_popover();
            cx.notify();
        }
        if self.click_through != Some(!over) {
            self.click_through = Some(!over);
            pin::set_click_through(window, !over);
        }
    }
}
