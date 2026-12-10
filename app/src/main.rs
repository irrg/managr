//! marmot: a rail pinned to the left edge of the screen. Collapsed it shows
//! workspaces and the current workspace's apps as icons; hovering expands it
//! into a sidebar with names and signals (docs/signal-format.md).

mod agents;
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
/// Transparent room past the open rail so its shadow isn't cut off.
const SHADOW_ROOM: f32 = 24.;
/// The second column, opened beside the rail to show what's inside an app.
const COLUMN: f32 = 300.;

struct Rail {
    signals: Vec<Signal>,
    signals_error: Option<String>,
    workspaces: Vec<WorkspaceData>,
    spaces: Vec<spaces::Space>,
    icons: icons::Icons,
    agents: Vec<agents::Agent>,
    wm_status: Option<String>,
    expanded: bool,
    /// Kept open, with windows moved over to make room.
    pinned: bool,
    /// Whether the window currently lets clicks through (pointer off the rail).
    click_through: Option<bool>,
    /// The second column is open (Herdr's agents, for now).
    column: bool,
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
        let agent_rx = agents::watch();
        cx.spawn(async move |this, cx| {
            while let Ok(list) = agent_rx.recv().await {
                if this.update(cx, |rail, cx| {
                    rail.agents = list;
                    cx.notify();
                }).is_err() {
                    break;
                }
            }
        })
        .detach();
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
        Rail { signals: Vec::new(), signals_error: None, workspaces: Vec::new(), spaces, icons: icons::Icons::default(), agents: Vec::new(), wm_status, expanded: pinned, pinned, click_through: None, column: false, height }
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

/// A Lucide icon and a readable name for a signal's source.
fn source_style(source: &str) -> (&'static str, String) {
    let s = source.to_lowercase();
    if s.contains("herdr") || s.contains("agent") {
        ("bot", "Agent".into())
    } else if s.contains("devonthink") {
        ("file-text", "DEVONthink".into())
    } else if s.contains("mail") {
        ("mail", "Mail".into())
    } else {
        ("bell", source.to_string())
    }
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
        // The most pressing agent state, for a badge on Herdr's icon.
        let herdr_state = self.agents.iter().map(|a| a.activity).min();
        let has_agents = !self.agents.is_empty();
        let apps: Vec<_> = apps.into_iter().map(|(name, win, image)| {
            let is_herdr = name.eq_ignore_ascii_case("herdr");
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
            let badge = if is_herdr {
                match herdr_state {
                    Some(agents::Activity::Blocked) => Some(("circle-alert", HIGH)),
                    Some(agents::Activity::Error) => Some(("circle-x", HIGH)),
                    Some(agents::Activity::Working) => Some(("loader", NORMAL)),
                    _ => None,
                }
            } else {
                None
            };
            let icon = div().relative().child(icon).when_some(badge, |el, (name, color)| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(-2.))
                        .right(px(-2.))
                        .rounded_full()
                        .bg(rgb(BG))
                        .child(assets::icon(name).size_3p5().text_color(rgb(color))),
                )
            });
            let opens = is_herdr && has_agents;
            let label = div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().flex_1().truncate().text_color(rgb(if focused { FG } else { MUTED })).child(name.clone()))
                .when(opens, |el| el.child(assets::icon("chevron-right").size_3p5().text_color(rgb(DIM))));
            let (window_id, server_id) = (win.id, win.window_server_id);
            row(format!("app-{name}").into(), expanded, icon, label)
                .when(opens && self.column, |el| el.bg(rgb(RAISED)))
                .on_hover(cx.listener(move |rail, hovered: &bool, _, cx| {
                    if *hovered && rail.column != opens {
                        rail.column = opens;
                        cx.notify();
                    }
                }))
                .on_click(move |_, _, _| {
                    wm::command(RiftCommand::Reactor(ReactorCommand::FocusWindow {
                        window_id,
                        window_server_id: server_id,
                    }))
                })
        }).collect();

        // Herdr's agents, shown in the second column: one row each, with a state icon.
        let agent_rows = self.agents.iter().map(|a| {
            let (icon, color) = match a.activity {
                agents::Activity::Blocked => ("circle-alert", HIGH),
                agents::Activity::Error => ("circle-x", HIGH),
                agents::Activity::Working => ("loader", NORMAL),
                agents::Activity::Done => ("circle-check", FG),
                agents::Activity::Idle => ("circle-pause", DIM),
            };
            let tile = div()
                .relative()
                .size_7()
                .rounded_md()
                .bg(rgb(RAISED))
                .flex()
                .items_center()
                .justify_center()
                .child(assets::icon("bot").size_4().text_color(rgb(MUTED)))
                .child(
                    div()
                        .absolute()
                        .bottom(px(-3.))
                        .right(px(-3.))
                        .rounded_full()
                        .bg(rgb(BG))
                        .child(assets::icon(icon).size_3p5().text_color(rgb(color))),
                );
            let sub = [Some(a.detail.clone()).filter(|d| !d.is_empty()), a.folder.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            let label = div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(div().truncate().text_color(rgb(FG)).child(a.name.clone()))
                .when(!sub.is_empty(), |el| el.child(div().truncate().text_xs().text_color(rgb(MUTED)).child(sub)));
            let terminal = a.terminal.clone();
            row(format!("agent-{}", a.terminal).into(), true, tile, label).h_12().on_click(move |_, _, _| {
                act(&signals::Action::focus_pane(&terminal))
            })
        });
        let agent_rows: Vec<_> = agent_rows.collect();

        // Signals: a count badge collapsed, the list expanded.
        let shown = self.shown_signals();
        let high = shown.iter().any(|s| s.urgency == "high");
        // An inbox icon like the other rows, with a small count pill on its
        // corner when anything is waiting.
        let badge = div()
            .relative()
            .size_7()
            .flex()
            .items_center()
            .justify_center()
            .child(assets::icon("inbox").size_4().text_color(rgb(if shown.is_empty() { DIM } else { FG })))
            .when(!shown.is_empty(), |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(-1.))
                        .right(px(-3.))
                        .h(px(14.))
                        .min_w(px(14.))
                        .px(px(3.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.))
                        .font_weight(FontWeight::BOLD)
                        .bg(rgb(if high { HIGH } else { NORMAL }))
                        .text_color(rgb(BG))
                        .child(shown.len().to_string()),
                )
            });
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
                    let (source_icon, source_label) = source_style(&sig.source);
                    let button = |id: String, name: &'static str| {
                        div()
                            .id(SharedString::from(id))
                            .size_6()
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(rgb(BORDER)))
                            .child(assets::icon(name).size_3p5().text_color(rgb(MUTED)))
                    };
                    let group = SharedString::from(format!("sig-{}", sig.name));
                    div()
                        .id(group.clone())
                        .group(group.clone())
                        .mx_2()
                        .mb_1p5()
                        .p_2p5()
                        .rounded_lg()
                        .bg(rgb(RAISED))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .hover(|s| s.border_color(rgb(MUTED)))
                        .flex()
                        .gap_2p5()
                        .on_click(move |_, _, _| {
                            if let Some(a) = &first {
                                act(a)
                            }
                        })
                        // Source icon, with the urgency as a small dot on its corner.
                        .child(
                            div()
                                .relative()
                                .flex_none()
                                .size_7()
                                .rounded_md()
                                .bg(rgb(BG))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(assets::icon(source_icon).size_4().text_color(rgb(FG)))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(-2.))
                                        .right(px(-2.))
                                        .size_2p5()
                                        .rounded_full()
                                        .border_2()
                                        .border_color(rgb(RAISED))
                                        .bg(rgb(dot)),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .text_color(rgb(DIM))
                                        .child(div().flex_1().truncate().child(source_label))
                                        .child(age(&sig.updated)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(FG))
                                        .line_clamp(2)
                                        .child(sig.title.clone()),
                                )
                                .when_some(sig.detail.clone(), |el, d| {
                                    el.child(div().text_xs().text_color(rgb(MUTED)).line_clamp(2).child(d))
                                })
                                // Snooze and dismiss appear on hover.
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_1()
                                        .h_6()
                                        .opacity(0.)
                                        .group_hover(group.clone(), |s| s.opacity(1.))
                                        .child(button(format!("snooze-{}", sig.name), "alarm-clock").on_click(
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                signals::snooze(&snooze, Duration::from_secs(3600))
                                            },
                                        ))
                                        .child(button(format!("dismiss-{}", sig.name), "check").on_click(
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                signals::dismiss(&dismiss)
                                            },
                                        )),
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
        let column = (self.column && !agent_rows.is_empty()).then(|| {
            div()
                .id("column")
                .absolute()
                .top_0()
                .left(px(EXPANDED))
                .h_full()
                .w(px(COLUMN))
                .flex_none()
                .overflow_hidden()
                .bg(rgb(BG))
                .rounded_tr(px(12.))
                .rounded_br(px(12.))
                .border_1()
                .border_l_0()
                .border_color(rgb(BORDER))
                .text_color(rgb(FG))
                .text_sm()
                .flex()
                .flex_col()
                .pt_3()
                .child(section("Herdr agents", true))
                .children(agent_rows)
        });
        let column_open = column.is_some();
        // The rail at the left edge; the column pinned just past the open rail.
        div().size_full().relative().children(column).child(
        div()
            .id("rail")
            .h_full()
            .w(px(if expanded { EXPANDED } else { RAIL }))
            .overflow_hidden()
            .bg(rgb(BG))
            // Square where the column joins it.
            .when(!column_open, |el| el.rounded_tr(px(12.)).rounded_br(px(12.)))
            .border_1()
            .border_l_0()
            .shadow(vec![
                // macOS style: a wide, faint blur plus a crisp edge.
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.16),
                    offset: gpui::point(px(0.), px(4.)),
                    blur_radius: px(20.),
                    spread_radius: px(0.),
                    inset: false,
                },
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.12),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ])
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
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(screen.origin, size(px(EXPANDED + COLUMN + SHADOW_ROOM), height)))),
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
                    let width = (if rail.expanded { EXPANDED } else { RAIL } + if rail.column { COLUMN } else { 0. }) as f64;
                    let x = pin::mouse_x() - left;
                    let over = (0.0..width).contains(&x);
                    if !over && rail.column {
                        rail.column = false;
                        cx.notify();
                    }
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
