//! marmot v0: a floating inbox of signals from herdr-core (docs/signal-format.md).

mod core;
mod signals;
mod wm;

use std::process::Command;
use std::time::{Duration, SystemTime};

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowKind, WindowOptions, TitlebarOptions, div, point,
    px, rgb, size,
};

use signals::Signal;

struct Inbox {
    signals: Vec<Signal>,
    error: Option<String>,
    loaded: bool,
    workspaces: Vec<rift_client::WorkspaceData>,
    wm_status: Option<String>,
}

impl Inbox {
    fn new(wm_started: Result<(), String>, cx: &mut Context<Self>) -> Self {
        let wm_status = wm_started.err();
        if wm_status.is_none() {
            let rx = wm::watch();
            cx.spawn(async move |this, cx| {
                while let Ok(update) = rx.recv().await {
                    let ok = this.update(cx, |inbox, cx| {
                        match update {
                            Ok(list) => {
                                inbox.workspaces = list;
                                inbox.wm_status = None;
                            }
                            Err(e) => inbox.wm_status = Some(e),
                        }
                        cx.notify();
                    });
                    if ok.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        let rx = signals::watch();
        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv().await {
                let ok = this.update(cx, |inbox, cx| {
                    match update {
                        Ok(list) => {
                            inbox.signals = list;
                            inbox.error = None;
                        }
                        Err(e) => inbox.error = Some(e),
                    }
                    inbox.loaded = true;
                    cx.notify();
                });
                if ok.is_err() {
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
        Inbox { signals: Vec::new(), error: None, loaded: false, workspaces: Vec::new(), wm_status }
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

// A dark palette until marmot has themes.
const BG: u32 = 0x1c1c1e;
const RAISED: u32 = 0x2c2c2e;
const FG: u32 = 0xf2f2f7;
const MUTED: u32 = 0xaeaeb2;
const DIM: u32 = 0x6e6e73;
const BORDER: u32 = 0x3a3a3c;
const HIGH: u32 = 0xff6961;
const NORMAL: u32 = 0x64d2ff;

fn button(id: SharedString, label: String, on_click: impl Fn(&mut App) + 'static) -> impl IntoElement {
    div()
        .id(id)
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .text_xs()
        .text_color(rgb(MUTED))
        .hover(|s| s.bg(rgb(BORDER)).text_color(rgb(FG)))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx)
        })
        .child(label)
}

impl Inbox {
    /// Spike: what Rift sees. Becomes the Dock strip.
    fn render_workspaces(&self) -> impl IntoElement {
        let rows = self.workspaces.iter().filter(|w| w.window_count > 0 || w.is_active).map(|w| {
            let mut apps: Vec<String> = w.windows.iter().filter_map(|win| win.app_name.clone()).collect();
            apps.dedup();
            div()
                .flex()
                .gap_2()
                .px_2p5()
                .py_1()
                .child(
                    div()
                        .w_20()
                        .truncate()
                        .text_color(rgb(if w.is_active { FG } else { MUTED }))
                        .when(w.is_active, |el| el.font_weight(gpui::FontWeight::SEMIBOLD))
                        .child(w.name.clone()),
                )
                .child(div().flex_1().truncate().text_xs().text_color(rgb(DIM)).child(apps.join(", ")))
        });
        div()
            .flex()
            .flex_col()
            .py_1()
            .border_b_1()
            .border_color(rgb(BORDER))
            .when_some(self.wm_status.clone(), |el, e| {
                el.child(div().px_3().py_1().text_xs().text_color(rgb(DIM)).child(e))
            })
            .children(rows)
    }
}

impl Render for Inbox {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut shown: Vec<&Signal> = self.signals.iter().filter(|s| !s.hidden()).collect();
        shown.sort_by(|a, b| a.rank().cmp(&b.rank()).then(b.updated.cmp(&a.updated)));
        let quiet = self.signals.len() - shown.len();
        let count = if quiet > 0 { format!("{} · {} snoozed", shown.len(), quiet) } else { shown.len().to_string() };

        let rows = shown.into_iter().map(|sig| {
            let name = sig.name.clone();
            let first = sig.actions.first().cloned();
            let dot = match sig.urgency.as_str() {
                "high" => HIGH,
                "low" => DIM,
                _ => NORMAL,
            };
            let mut buttons: Vec<gpui::AnyElement> = sig
                .actions
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let a = a.clone();
                    let label = a.label.clone().unwrap_or_else(|| a.kind.clone());
                    button(format!("act-{name}-{i}").into(), label, move |_| act(&a)).into_any_element()
                })
                .collect();
            let (snooze, dismiss) = (sig.clone(), sig.clone());
            buttons.push(
                button(format!("snooze-{name}").into(), "Snooze 1h".into(), move |_| {
                    signals::snooze(&snooze, Duration::from_secs(3600))
                })
                .into_any_element(),
            );
            buttons.push(
                button(format!("dismiss-{name}").into(), "Dismiss".into(), move |_| signals::dismiss(&dismiss))
                    .into_any_element(),
            );
            div()
                .id(SharedString::from(format!("sig-{name}")))
                .flex()
                .flex_col()
                .gap_0p5()
                .px_2p5()
                .py_2()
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
                        .child(div().size_2().rounded_full().bg(rgb(dot)))
                        .child(div().flex_1().truncate().font_weight(gpui::FontWeight::SEMIBOLD).child(sig.title.clone()))
                        .child(div().text_xs().text_color(rgb(DIM)).child(age(&sig.updated))),
                )
                .when_some(sig.detail.clone(), |el, d| {
                    el.child(div().pl_4().truncate().text_xs().text_color(rgb(MUTED)).child(d))
                })
                .child(div().flex().pl_3().gap_0p5().children(buttons))
        });

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(FG))
            .text_sm()
            .child(
                // Room for the traffic lights on the left.
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pl_20()
                    .pr_3()
                    .h_8()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child("Signals"))
                    .child(div().text_xs().text_color(rgb(DIM)).child(count)),
            )
            .child(self.render_workspaces())
            .when_some(self.error.clone(), |el, e| el.child(div().px_3().py_2().text_xs().text_color(rgb(HIGH)).child(e)))
            .child(
                div()
                    .id("signals")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .p_1()
                    .gap_0p5()
                    .overflow_y_scroll()
                    .when(self.loaded && self.error.is_none() && self.signals.iter().all(|s| s.hidden()), |el| {
                        el.child(div().p_3().text_color(rgb(DIM)).child("Nothing needs you."))
                    })
                    .children(rows),
            )
    }
}

fn main() {
    // Rift's crash-recovery helper re-runs this executable.
    rift_wm::embed::handle_recovery_arg();
    gpui_platform::application().run(|cx: &mut App| {
        let wm_started = wm::start();
        if let Err(e) = &wm_started {
            eprintln!("marmot: window engine not started: {e}");
        }
        let bounds = Bounds::centered(None, size(px(340.), px(520.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("marmot".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(10.), px(9.))),
            }),
            // Floats above other apps' windows, like a utility panel.
            kind: WindowKind::PopUp,
            ..Default::default()
        };
        cx.open_window(options, |_, cx| cx.new(|cx| Inbox::new(wm_started, cx))).expect("cannot open the marmot window");
        cx.activate(true);
    });
}
