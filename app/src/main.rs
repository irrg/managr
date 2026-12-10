//! marmot: a rail pinned to the left edge of the screen. Collapsed it shows
//! workspaces and the current workspace's apps as icons; hovering expands it
//! into a sidebar with names and signals (docs/signal-format.md).

mod assets;
mod core;
mod icons;
mod pin;
mod signals;
mod spaces;
mod state;
mod wm;

use std::process::Command;
use std::time::{Duration, SystemTime};

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, FontWeight, Hsla, Pixels, SharedString, Window, WindowBounds, WindowKind, WindowOptions,
    div, px, rgb, size,
};
use rift_client::{ReactorCommand, RiftCommand, WorkspaceData};

use signals::Signal;

/// Collapsed width. Rift keeps windows this far from the left edge.
pub const RAIL: f32 = 56.;
const EXPANDED: f32 = 300.;

struct Rail {
    signals: Vec<Signal>,
    signals_error: Option<String>,
    workspaces: Vec<WorkspaceData>,
    spaces: Vec<spaces::Space>,
    icons: icons::Icons,
    wm_status: Option<String>,
    expanded: bool,
    /// Kept open, with windows moved over to make room.
    pinned: bool,
    /// Whether the window currently lets clicks through (pointer off the rail).
    click_through: Option<bool>,
    #[allow(dead_code)]
    height: Pixels,
}

impl Rail {
    fn new(wm_started: Result<(), String>, spaces: Vec<spaces::Space>, pinned: bool, height: Pixels, cx: &mut Context<Self>) -> Self {
        let wm_status = wm_started.err();
        if wm_status.is_none() {
            let rx = wm::watch();
            wm::remember_managed();
            cx.spawn(async move |this, cx| {
                while let Ok(update) = rx.recv().await {
                    let alive = this.update(cx, |rail, cx| {
                        match update {
                            Ok(snapshot) => {
                                rail.workspaces = snapshot.workspaces;
                                rail.wm_status = None;
                            }
                            Err(e) => rail.wm_status = Some(e),
                        }
                        cx.notify();
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        let rx = signals::watch();
        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv().await {
                let alive = this.update(cx, |rail, cx| {
                    match update {
                        Ok(list) => {
                            rail.signals = list;
                            rail.signals_error = None;
                        }
                        Err(e) => rail.signals_error = Some(e),
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        // Ages and snooze expiry move with the clock.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Rail { signals: Vec::new(), signals_error: None, workspaces: Vec::new(), spaces, icons: icons::Icons::default(), wm_status, expanded: pinned, pinned, click_through: None, height }
    }

    fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        self.pinned = !self.pinned;
        state::set_bool("pinned", self.pinned);
        spaces::set_left_gap(gap(self.pinned));
        cx.notify();
    }

    fn set_expanded(&mut self, expanded: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.expanded == expanded {
            return;
        }
        self.expanded = expanded;
        let _ = window;
        cx.notify();
    }

    fn shown_signals(&self) -> Vec<&Signal> {
        let mut shown: Vec<&Signal> = self.signals.iter().filter(|s| !s.hidden()).collect();
        shown.sort_by(|a, b| a.rank().cmp(&b.rank()).then(b.updated.cmp(&a.updated)));
        shown
    }
}

fn act(action: &signals::Action) {
    let spawn = |cmd: &str, args: &[&str]| {
        let _ = Command::new(cmd).args(args).spawn();
    };
    match action.kind.as_str() {
        "focus-pane" => {
            if let Some(t) = &action.terminal {
                spawn("herdr-app", &["do", "pane.focus", "--terminal", t]);
                spawn("open", &["-a", "Herdr"]);
            }
        }
        "open-url" => {
            if let Some(u) = &action.url {
                spawn("open", &[u]);
            }
        }
        "run" => {
            if let Some((cmd, rest)) = action.argv.split_first() {
                let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
                spawn(cmd, &rest);
            }
        }
        _ => {}
    }
}

fn age(iso: &str) -> String {
    let Some(t) = signals::parse_time(iso) else { return String::new() };
    let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..60 => "now".into(),
        60..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

// Linear-ish dark palette until marmot has themes.
const BG: u32 = 0x0f0f11;
const RAISED: u32 = 0x1c1c20;
const FG: u32 = 0xe8e8ec;
const MUTED: u32 = 0x9a9aa2;
const DIM: u32 = 0x5c5c64;
const BORDER: u32 = 0x232328;
const HIGH: u32 = 0xff6961;
const NORMAL: u32 = 0x64d2ff;

/// A stable color per app, until real app icons.
fn app_color(name: &str) -> Hsla {
    let h = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    gpui::hsla((h % 360) as f32 / 360., 0.45, 0.42, 1.)
}

fn initials(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>()
}

/// Rift's left gap: the rail's drawn width.
fn gap(pinned: bool) -> u32 {
    if pinned { EXPANDED as u32 } else { RAIL as u32 }
}

/// One rail row: a fixed 56px icon column, then a label shown when expanded.
fn row(id: SharedString, expanded: bool, icon: impl IntoElement, label: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h_9()
        .mx_1p5()
        .rounded_md()
        .hover(|s| s.bg(rgb(RAISED)))
        .child(div().w(px(RAIL - 12.)).flex().justify_center().flex_none().child(icon))
        .child(div().flex_1().min_w_0().pr_2().when(!expanded, |el| el.opacity(0.)).child(label))
}

fn section(title: &str, expanded: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .h_6()
        .mt_3()
        .mx_1p5()
        .text_xs()
        .text_color(rgb(DIM))
        .child(
            div()
                .w(px(RAIL - 12.))
                .flex_none()
                .flex()
                .justify_center()
                .child(div().w_4().h(px(1.)).bg(rgb(BORDER)).when(expanded, |el| el.opacity(0.))),
        )
        .child(div().flex_1().truncate().when(!expanded, |el| el.opacity(0.)).child(title.to_string()))
}

impl Render for Rail {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let expanded = self.expanded;
        let active = self.workspaces.iter().find(|w| w.is_active);

        // Workspaces: Lucide icons (any text works too), the active one lit.
        let workspaces = self.workspaces.iter().map(|w| {
            let index = w.index;
            let icon = div()
                .size_7()
                .rounded_md()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if w.is_active { FG } else { MUTED }))
                .when(w.is_active, |el| el.bg(rgb(RAISED)).border_1().border_color(rgb(BORDER)))
                .child(match self.spaces.get(w.index).map(|s| s.icon.as_str()) {
                    Some(name) if assets::has_icon(name) => assets::icon(name)
                        .size_4()
                        .text_color(rgb(if w.is_active { FG } else { MUTED }))
                        .into_any_element(),
                    Some(text) => div().child(text.to_string()).into_any_element(),
                    None => div().child((w.index + 1).to_string()).into_any_element(),
                });
            let label = div()
                .flex()
                .justify_between()
                .child(div().truncate().text_color(rgb(if w.is_active { FG } else { MUTED })).child(
                    self.spaces.get(w.index).map(|s| s.name.clone()).unwrap_or_else(|| w.name.clone()),
                ))
                .child(div().text_xs().text_color(rgb(DIM)).when(w.index < 9, |el| el.child(format!("⌥{}", w.index + 1))));
            row(format!("ws-{}", w.id).into(), expanded, icon, label).on_click(move |_, _, _| {
                wm::command(RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)))
            })
        });

        // The active workspace's apps, one icon each.
        let mut apps: Vec<(String, rift_client::WindowData, Option<std::sync::Arc<gpui::Image>>)> = Vec::new();
        for win in active.map(|w| w.windows.as_slice()).unwrap_or_default() {
            let name = win.app_name.clone().unwrap_or_else(|| "?".into());
            if !apps.iter().any(|(n, _, _)| *n == name) {
                let image = win.bundle_id.as_deref().and_then(|b| self.icons.get(b));
                apps.push((name, win.clone(), image));
            }
        }
        let apps = apps.into_iter().map(|(name, win, image)| {
            let focused = active.is_some_and(|w| w.windows.iter().any(|x| x.is_focused && x.app_name.as_deref() == Some(&name)));
            let icon = div()
                .size_8()
                .rounded_lg()
                .flex()
                .items_center()
                .justify_center()
                .when(focused, |el| el.bg(rgb(RAISED)).border_1().border_color(rgb(MUTED)))
                .child(match image {
                    Some(image) => gpui::img(image).size_7().into_any_element(),
                    None => div()
                        .size_6()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff))
                        .bg(app_color(&name))
                        .child(initials(&name))
                        .into_any_element(),
                });
            let label = div().truncate().text_color(rgb(if focused { FG } else { MUTED })).child(name.clone());
            let (window_id, server_id) = (win.id, win.window_server_id);
            row(format!("app-{name}").into(), expanded, icon, label).on_click(move |_, _, _| {
                wm::command(RiftCommand::Reactor(ReactorCommand::FocusWindow {
                    window_id,
                    window_server_id: server_id,
                }))
            })
        });

        // Signals: a count badge collapsed, the list expanded.
        let shown = self.shown_signals();
        let high = shown.iter().any(|s| s.urgency == "high");
        let badge = div()
            .size_7()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .when(shown.is_empty(), |el| el.border_1().border_color(rgb(BORDER)).text_color(rgb(DIM)))
            .when(!shown.is_empty(), |el| el.bg(rgb(if high { HIGH } else { NORMAL })).text_color(rgb(BG)))
            .child(shown.len().to_string());
        let signal_rows: Vec<gpui::AnyElement> = {
            shown
                .iter()
                .map(|sig| {
                    let first = sig.actions.first().cloned();
                    let (snooze, dismiss) = ((*sig).clone(), (*sig).clone());
                    let dot = match sig.urgency.as_str() {
                        "high" => HIGH,
                        "low" => DIM,
                        _ => NORMAL,
                    };
                    div()
                        .id(SharedString::from(format!("sig-{}", sig.name)))
                        .mx_1p5()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .hover(|s| s.bg(rgb(RAISED)))
                        .on_click(move |_, _, _| {
                            if let Some(a) = &first {
                                act(a)
                            }
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().size_2().flex_none().rounded_full().bg(rgb(dot)))
                                .child(div().flex_1().truncate().text_color(rgb(FG)).child(sig.title.clone()))
                                .child(div().text_xs().text_color(rgb(DIM)).child(age(&sig.updated))),
                        )
                        .when_some(sig.detail.clone(), |el, d| {
                            el.child(div().pl_4().truncate().text_xs().text_color(rgb(MUTED)).child(d))
                        })
                        .child(
                            div()
                                .flex()
                                .pl_4()
                                .gap_2()
                                .text_xs()
                                .text_color(rgb(DIM))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("snooze-{}", sig.name)))
                                        .hover(|s| s.text_color(rgb(FG)))
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            signals::snooze(&snooze, Duration::from_secs(3600))
                                        })
                                        .child("Snooze 1h"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("dismiss-{}", sig.name)))
                                        .hover(|s| s.text_color(rgb(FG)))
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            signals::dismiss(&dismiss)
                                        })
                                        .child("Dismiss"),
                                ),
                        )
                        .into_any_element()
                })
                .collect()
        };

        let status = self.wm_status.clone().or_else(|| self.signals_error.clone());

        // The window is always full width and transparent; the panel clips a
        // full-width column to the rail, so expanding reveals instead of
        // resizing or reflowing. Clicks fall through the transparent part.
        div().size_full().child(
        div()
            .id("rail")
            .h_full()
            .w(px(if expanded { EXPANDED } else { RAIL }))
            .overflow_hidden()
            .bg(rgb(BG))
            .border_r_1()
            .border_color(rgb(BORDER))
            .text_color(rgb(FG))
            .text_sm()
            .child(
            div()
            .w(px(EXPANDED))
            .h_full()
            .flex()
            .flex_col()
            .child(
                row(
                    "home".into(),
                    expanded,
                    div()
                        .size_7()
                        .rounded_lg()
                        .bg(rgb(RAISED))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(assets::icon("paw-print").size_4().text_color(rgb(FG))),
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("marmot"))
                        .child(
                            div()
                                .id("pin")
                                .size_7()
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .hover(|s| s.bg(rgb(BORDER)))
                                .on_click(cx.listener(|rail, _, _, cx| {
                                    cx.stop_propagation();
                                    rail.toggle_pinned(cx)
                                }))
                                .child(
                                    assets::icon(if self.pinned { "pin" } else { "pin-off" })
                                        .size_4()
                                        .text_color(rgb(if self.pinned { FG } else { MUTED })),
                                ),
                        ),
                )
                .mt_3(),
            )
            .child(section("Workspaces", expanded))
            .children(workspaces)
            .child(section(active.map(|w| w.name.as_str()).unwrap_or("Apps"), expanded))
            .child(div().id("apps").flex_1().flex().flex_col().overflow_y_scroll().children(apps))
            .child(section("Signals", expanded))
            .child(row("signals".into(), expanded, badge, div().text_color(rgb(MUTED)).child(match shown.len() {
                0 => "Nothing needs you".to_string(),
                1 => "1 signal".to_string(),
                n => format!("{n} signals"),
            })))
            .child(
                div()
                    .id("signal-list")
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .pb_2()
                    .when(!expanded, |el| el.opacity(0.))
                    .children(signal_rows),
            )
            .when_some(status, |el, s| {
                el.child(div().px_4().py_2().text_xs().text_color(rgb(DIM)).when(!expanded, |el| el.opacity(0.)).child(s))
            })
            .child(div().h_3()),
            ))
    }
}

fn main() {
    // Rift's crash-recovery helper re-runs this executable.
    rift_wm::embed::handle_recovery_arg();
    gpui_platform::application().with_assets(assets::Assets).run(|cx: &mut App| {
        let spaces = spaces::load();
        if let Err(e) = spaces::sync_rift_config(&spaces) {
            eprintln!("marmot: cannot update Rift's config: {e}");
        }
        let screen = cx
            .primary_display()
            .map(|d| d.visible_bounds())
            .unwrap_or_else(|| Bounds::new(gpui::point(px(0.), px(25.)), size(px(1440.), px(875.))));
        // Pinned unless set otherwise: on big screens (a desktop display) the
        // room is there; on a laptop the rail starts collapsed.
        let pinned = state::get_bool("pinned").unwrap_or(screen.size.width > px(2000.));
        spaces::set_left_gap(gap(pinned));
        let wm_started = wm::start();
        if let Err(e) = &wm_started {
            eprintln!("marmot: window engine not started: {e}");
        }
        let height = screen.size.height;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(screen.origin, size(px(EXPANDED), height)))),
            window_background: gpui::WindowBackgroundAppearance::Transparent,
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            focus: false,
            ..Default::default()
        };
        let handle = cx
            .open_window(options, |_, cx| cx.new(|cx| Rail::new(wm_started, spaces, pinned, height, cx)))
            .expect("cannot open the marmot rail");
        let _ = handle.update(cx, |_, window, _| pin::always_on_top(window));
        // The window is wider than what it draws. Outside the drawn rail it must
        // let clicks through, but a click-through window gets no mouse events,
        // so hover is tracked here: about 30 checks a second, a few
        // microseconds each, nothing redrawn unless the state changes.
        let left = screen.origin.x.as_f32() as f64;
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                let ok = handle.update(cx, |rail, window, cx| {
                    let width = if rail.expanded { EXPANDED } else { RAIL } as f64;
                    let x = pin::mouse_x() - left;
                    let over = (0.0..width).contains(&x);
                    if rail.click_through != Some(!over) {
                        rail.click_through = Some(!over);
                        pin::set_click_through(window, !over);
                    }
                    rail.set_expanded(over || rail.pinned, window, cx);
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    });
}
