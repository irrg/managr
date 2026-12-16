//! The Preferences window: Mods and Permissions.
//!
//! Mods: every installed mod in a list (with its on/off switch), and beside
//! it the selected mod's block of settings.json in a JSON editor, with the
//! settings it accepts listed below. The rail, popovers and the window
//! manager (spaces, pinned apps) are mods too, so they're set up here.
//!
//! Permissions: each one's status, re-checked while the window is open, and
//! the System Settings page that changes it.
//!
//! Native, not a mod: it has to work when a mod is broken.

use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Bounds, Context, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, WindowBounds, WindowHandle, WindowOptions, div,
    px, size,
};
use gpui_base::input::{EditorState, InputEvent};

use crate::{assets, json_edit, mods, palette::p, permissions};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Mods,
    Permissions,
}

impl Section {
    const ALL: [Section; 2] = [Section::Mods, Section::Permissions];

    fn title(self) -> &'static str {
        match self {
            Section::Mods => "Mods",
            Section::Permissions => "Permissions",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Mods => "blocks",
            Section::Permissions => "shield-check",
        }
    }
}

pub struct Prefs {
    section: Section,
    perms: Vec<permissions::Permission>,
    checked: Option<Instant>,
    /// Each permission's status when Preferences first checked: a change
    /// since needs a relaunch to take hold.
    at_launch: Vec<(String, permissions::Status)>,
    /// The mod selected in the list, and the editor holding its block.
    selected: String,
    editor: Option<Entity<EditorState>>,
    /// Which mod's block the editor holds, the text it was loaded with (so
    /// edits show as unsaved), and settings.json's change time then.
    editing: Option<String>,
    loaded: String,
    loaded_at: Option<std::time::SystemTime>,
    /// Unsaved edits to other mods' blocks, kept while you look elsewhere.
    drafts: std::collections::HashMap<String, String>,
    /// After Save: saved, or what's wrong. While typing: what's wrong.
    note: Option<Result<(), String>>,
}

/// How often the Permissions section re-checks (changes made in System
/// Settings show up without reopening).
const RECHECK: Duration = Duration::from_secs(2);

/// Green for allowed, red for not, amber for not asked.
fn good() -> Hsla {
    gpui::rgb(0x2da44e).into()
}
fn bad() -> Hsla {
    gpui::rgb(0xe5484d).into()
}
fn warn() -> Hsla {
    gpui::rgb(0xd29922).into()
}

impl Prefs {
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(170.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_2()
            .pt(px(40.)) // clear of the window's buttons
            .bg(p().rail)
            .border_r_1()
            .border_color(p().border)
            .children(Section::ALL.into_iter().map(|s| {
                let current = s == self.section;
                div()
                    .id(SharedString::from(format!("section-{}", s.title())))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_8()
                    .px_2()
                    .rounded_md()
                    .text_sm()
                    .text_color(if current { p().fg } else { p().muted })
                    .when(current, |el| el.bg(p().wash(0.1)))
                    .hover(|st| st.bg(p().wash(0.06)))
                    .on_click(cx.listener(move |prefs, _, _, cx| {
                        prefs.section = s;
                        cx.notify();
                    }))
                    .child(assets::icon(s.icon()).size_4())
                    .child(s.title())
            }))
    }

    fn heading(title: &str) -> impl IntoElement {
        div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(p().fg).pb_2().child(title.to_string())
    }

    /// A row: a title and what it's for on the left, a control on the right.
    fn row(id: String, title: String, why: impl Into<SharedString>, control: impl IntoElement) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(id))
            .flex()
            .items_center()
            .gap_3()
            .py_2p5()
            .border_b_1()
            .border_color(p().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().text_color(p().fg).child(title))
                    .child(div().text_xs().text_color(p().muted).child(why.into())),
            )
            .child(control)
    }

    fn button(id: String, label: &str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(id))
            .flex_none()
            .px_2()
            .py_0p5()
            .rounded_md()
            .border_1()
            .border_color(p().border)
            .text_xs()
            .text_color(p().fg)
            .hover(|st| st.bg(p().wash(0.08)))
            .child(label.to_string())
    }

    fn permissions(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.checked.is_none_or(|t| t.elapsed() >= RECHECK) {
            // Managr's, as it left them (this window's own app has its own).
            self.perms = permissions::published(false);
            self.checked = Some(Instant::now());
            if self.at_launch.is_empty() {
                self.at_launch = permissions::published(true).into_iter().map(|p| (p.title, p.status)).collect();
            }
        }
        // Allowed since Managr started: the window engine and screen
        // pictures only pick that up on a fresh start.
        let changed = self
            .perms
            .iter()
            .any(|p| self.at_launch.iter().any(|(t, s)| *t == p.title && *s != p.status && p.status == permissions::Status::Allowed));
        div()
            .flex()
            .flex_col()
            .child(Self::heading("Permissions"))
            .child(div().text_xs().text_color(p().muted).pb_2().child(
                "macOS asks the first time Managr needs each one. This page re-checks every two seconds while it's open.",
            ))
            .when(changed, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .my_2()
                        .p_3()
                        .rounded_md()
                        .bg(p().wash(0.05))
                        .child(div().flex_1().text_sm().child("A permission changed. Relaunch Managr so it takes hold."))
                        .child(Self::button("relaunch".into(), "Relaunch").on_click(cx.listener(|_, _, _, cx| relaunch(cx)))),
                )
            })
            .children(self.perms.clone().into_iter().map(|perm| {
                use permissions::Status::*;
                let (mark, color) = match perm.status {
                    Allowed => ("✅", good()),
                    Denied => ("⛔️", bad()),
                    NotAsked => ("⚠️", warn()),
                    Unknown => ("", p().muted),
                };
                let url = perm.settings_url.clone();
                let status = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color)
                            .when(!mark.is_empty(), |el| el.child(mark))
                            .child(perm.status.label()),
                    )
                    .when(perm.status != Allowed, |el| {
                        el.child(
                            Self::button(format!("open-{}", perm.title), "Open Settings")
                                .on_click(move |_, _, _| permissions::open_settings(&url)),
                        )
                    });
                Self::row(format!("perm-{}", perm.title), perm.title.clone(), perm.why, status)
            }))
    }

    /// Loads the selected mod's block into the editor, making the editor
    /// the first time. Typing marks JSON errors as they happen. Switching
    /// mods keeps unsaved edits as a draft; settings.json changing elsewhere
    /// (a switch, an edit by hand) reloads the block, unless it has unsaved
    /// edits, which are kept and the change mentioned.
    fn ensure_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<EditorState> {
        if self.editor.is_none() {
            let editor = json_edit::editor(String::new(), window, cx);
            cx.subscribe(&editor, |prefs, editor, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    prefs.note = json_edit::mark_errors(&editor, cx).map(Err);
                    cx.notify();
                }
            })
            .detach();
            self.editor = Some(editor);
        }
        let editor = self.editor.clone().unwrap();
        let current = editor.read(cx).value().to_string();
        let dirty = self.editing.is_some() && current != self.loaded;
        if self.editing.as_deref() != Some(&self.selected) {
            // Leaving a mod with unsaved edits: keep them for later.
            if let Some(old) = self.editing.take()
                && dirty
            {
                self.drafts.insert(old, current);
            }
            let saved = mods::settings_document(&self.selected);
            let text = self.drafts.remove(&self.selected).unwrap_or_else(|| saved.clone());
            editor.update(cx, |st, cx| st.set_value(text, window, cx));
            json_edit::mark_errors(&editor, cx);
            self.loaded = saved;
            self.loaded_at = crate::settings::stamp();
            self.editing = Some(self.selected.clone());
            self.note = None;
        } else if crate::settings::stamp() != self.loaded_at {
            self.loaded_at = crate::settings::stamp();
            if dirty {
                self.note = Some(Err("settings.json changed while you were editing. Save keeps your text; Revert shows the file's.".into()));
            } else {
                let text = mods::settings_document(&self.selected);
                editor.update(cx, |st, cx| st.set_value(text.clone(), window, cx));
                json_edit::mark_errors(&editor, cx);
                self.loaded = text;
            }
        }
        editor
    }

    /// The list of mods: icon, name, and a switch for those that can be off.
    fn mod_list(&self, names: &[String], cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("mod-list")
            .w(px(210.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .pr_3()
            .border_r_1()
            .border_color(p().border)
            .overflow_y_scroll()
            .children(names.iter().cloned().map(|name| {
                let current = name == self.selected;
                let title = mods::title(&name).unwrap_or_else(|| name.clone());
                let icon = mods::icon(&name).filter(|i| assets::has_icon(i)).unwrap_or_else(|| "blocks".into());
                let fixed = mods::is_fixed(&name);
                let on = mods::is_enabled(&name);
                let pick = name.clone();
                let toggle = name.clone();
                div()
                    .id(SharedString::from(format!("mod-{name}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_9()
                    .px_2()
                    .rounded_md()
                    .when(current, |el| el.bg(p().wash(0.1)))
                    .hover(|st| st.bg(p().wash(0.06)))
                    .on_click(cx.listener(move |prefs, _, _, cx| {
                        prefs.selected = pick.clone();
                        cx.notify();
                    }))
                    .child(assets::icon(&icon).size_4().text_color(if on { p().fg } else { p().dim }))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(if on { p().fg } else { p().muted }).child(title))
                    // Hosts, the window manager and the window preview can't
                    // be off: they're how Managr works.
                    .when(!fixed, |el| {
                        el.child(div().id(SharedString::from(format!("switch-{name}"))).child(crate::ui::switch(on)).on_click(cx.listener(
                            move |_, _, _, cx| {
                                cx.stop_propagation();
                                mods::set_enabled(&toggle, !on);
                                // Whatever shows mods draws again.
                                cx.refresh_windows();
                                cx.notify();
                            },
                        )))
                    })
            }))
            .child(
                div()
                    .id("reveal-mods")
                    .mt_3()
                    .px_2()
                    .text_xs()
                    .text_color(p().muted)
                    .hover(|st| st.text_color(p().fg))
                    .on_click(|_, _, _| {
                        let dir = mods::user_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::process::Command::new("open").arg(&dir).spawn();
                    })
                    .child("Open the mods folder ›"),
            )
    }

    /// The selected mod: what it is, its settings in the editor, and what
    /// it accepts.
    fn mod_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.selected.clone();
        let editor = self.ensure_editor(window, cx);
        let title = mods::title(&name).unwrap_or_else(|| name.clone());
        let built_in = mods::builtin_dir().join(&name).join("mod.json").is_file();
        let mut notes = vec![
            match (mods::is_yours(&name), built_in) {
                (true, true) => "Your copy of a built-in mod",
                (true, false) => "Yours",
                _ => "Built in",
            }
            .to_string(),
        ];
        if mods::is_service(&name) {
            notes.push("Runs without drawing anything".into());
        } else if mods::is_host(&name) {
            notes.push("A place mods go".into());
        } else if mods::is_fixed(&name) {
            notes.push("Part of Managr: always on".into());
        }
        if let Some(v) = mods::newer_spec(&name) {
            notes.push(format!("Written for mod spec {v}, newer than this Managr"));
        }
        if let Some(stack) = mods::stack(&name) {
            notes.push(format!("Made of {}", stack.join(", ")));
        }
        notes.extend(mods::placements(&name));
        let note = match &self.note {
            Some(Ok(())) => div().text_xs().text_color(good()).child("✅ Saved. Changes apply within a second."),
            Some(Err(e)) => div().text_xs().text_color(bad()).child(format!("⛔️ {e}")),
            None => div().text_xs().text_color(p().dim).child(format!("\"{name}\" in ~/.config/managr/settings.json. Uncomment a setting to change it; your comments are kept.")),
        };
        let (save, revert) = (editor.clone(), editor.clone());
        let (save_name, revert_name) = (name.clone(), name.clone());
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .pl_4()
            .when_some(crate::settings::problem(), |el, problem| {
                el.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .bg(p().wash(0.05))
                        .text_xs()
                        .text_color(bad())
                        .child(format!("⛔️ {problem}. Until it's fixed, every setting counts as unset; Managr won't write to it.")),
                )
            })
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().text_xs().text_color(p().muted).child(notes.join(" · ")))
                    // A built-in mod is worked on as your copy: made on
                    // request, dropped to go back to the built-in.
                    .when(built_in && !mods::is_yours(&name), |el| {
                        let n = name.clone();
                        el.child(Self::button("copy-mod".into(), "Edit a Copy").on_click(cx.listener(move |prefs, _, _, cx| {
                            match mods::copy_builtin(&n) {
                                Ok(dir) => {
                                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                                    prefs.note = None;
                                }
                                Err(e) => prefs.note = Some(Err(e)),
                            }
                            cx.notify();
                        })))
                    })
                    .when(mods::is_yours(&name), |el| {
                        let n = name.clone();
                        el.child(Self::button("show-mod".into(), "Show in Finder").on_click(move |_, _, _| {
                            let _ = std::process::Command::new("open").arg(mods::user_dir().join(&n)).spawn();
                        }))
                    })
                    .when(built_in && mods::is_yours(&name), |el| {
                        let n = name.clone();
                        el.child(Self::button("drop-mod".into(), "Use Built-in").on_click(cx.listener(move |prefs, _, _, cx| {
                            prefs.note = mods::drop_copy(&n).err().map(Err);
                            cx.notify();
                        })))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(220.))
                    .rounded_md()
                    .border_1()
                    .border_color(p().border)
                    .bg(p().wash(0.03))
                    .overflow_hidden()
                    .font_family("Menlo")
                    .text_sm()
                    .child(gpui_base::input::Editor::new(&editor)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(note))
                    .child(Self::button("settings-revert".into(), "Revert").on_click(cx.listener(move |prefs, _, window, cx| {
                        let text = mods::settings_document(&revert_name);
                        revert.update(cx, |st, cx| st.set_value(text.clone(), window, cx));
                        json_edit::mark_errors(&revert, cx);
                        prefs.loaded = text;
                        prefs.loaded_at = crate::settings::stamp();
                        prefs.drafts.remove(&revert_name);
                        prefs.note = None;
                        cx.notify();
                    })))
                    .child(Self::button("settings-save".into(), "Save").on_click(cx.listener(move |prefs, _, _, cx| {
                        let text = save.read(cx).value().to_string();
                        let result = crate::settings::save_block(&save_name, &text);
                        if result.is_ok() {
                            // Saved: what's in the editor is the file now.
                            prefs.loaded = text;
                            prefs.loaded_at = crate::settings::stamp();
                            prefs.drafts.remove(&save_name);
                        }
                        prefs.note = Some(result);
                        cx.notify();
                    }))),
            )
    }

    fn mods(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Managr's own first (hosts, window manager, window preview),
        // then the rest by name.
        let mut names = mods::names();
        names.sort_by_key(|n| (!mods::is_fixed(n), n.clone()));
        if !names.contains(&self.selected) {
            self.selected = names.first().cloned().unwrap_or_default();
        }
        let detail = self.mod_detail(window, cx).into_any_element();
        let list = self.mod_list(&names, cx).into_any_element();
        div().size_full().flex().child(list).child(detail)
    }
}

/// Starts Managr afresh (permissions it only reads at launch).
fn relaunch(cx: &mut App) {
    if let Some(app) = crate::pin::app_bundle() {
        let _ = std::process::Command::new("sh").arg("-c").arg(format!("sleep 1; open '{}'", app.display())).spawn();
    }
    cx.quit();
}

impl Render for Prefs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mods_page = self.section == Section::Mods;
        let content = match self.section {
            Section::Permissions => self.permissions(cx).into_any_element(),
            Section::Mods => self.mods(window, cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .bg(p().column)
            .text_color(p().fg)
            .child(self.sidebar(cx))
            .child(
                // min_w_0: without it a flex child grows to its widest line
                // and runs past the window instead of wrapping.
                div()
                    .id("prefs-content")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px_6()
                    .pt(px(40.))
                    .pb_6()
                    // Mods fills the window (the list and editor scroll on
                    // their own); Permissions scrolls as a page.
                    .when(!mods_page, |el| el.overflow_y_scroll())
                    .child(div().w_full().h_full().min_w_0().child(content)),
            )
    }
}

/// Where a running Preferences process leaves its pid, so Managr brings it
/// forward rather than opening another.
pub fn pid_file() -> std::path::PathBuf {
    crate::mods::support().join("preferences.pid")
}

/// Opens Preferences in a process of its own (`Managr --preferences`), or
/// brings the open one forward. Its own process is a regular app: in
/// ⌘-Tab and with a menu bar while open, as Managr itself isn't.
pub fn show() {
    if let Some(pid) = std::fs::read_to_string(pid_file()).ok().and_then(|t| t.trim().parse::<i32>().ok())
        && crate::pin::activate_pid(pid)
    {
        return;
    }
    let Some(app) = crate::pin::app_bundle() else {
        eprintln!("managr: cannot find Managr.app to open Preferences");
        return;
    };
    // Through a helper app, so ⌘-Tab calls it Managr Preferences.
    let launch = crate::tile::helper_app("Managr Preferences", "Managr Preferences", "dev.irrg.managr.preferences", &app).unwrap_or(app);
    let _ = std::process::Command::new("open").args(["-n", "--stdout", crate::tile::SUB_LOG, "--stderr", crate::tile::SUB_LOG]).arg(&launch).args(["--args", "--preferences"]).spawn();
}

/// Runs the Preferences process: its window, and the process ends when it
/// closes.
pub fn run() {
    gpui_platform::application().with_assets(crate::assets::Assets).run(|cx: &mut App| {
        // Its own icon in ⌘-Tab and the Dock.
        crate::pin::set_icon("settings");
        // herdr's runtime: the editor's keys (copy, paste…) and the theme.
        std::mem::forget(crate::mods::Mods::new(cx));
        let _ = std::fs::create_dir_all(crate::mods::support());
        let _ = std::fs::write(pid_file(), std::process::id().to_string());
        if open(None, cx).is_none() {
            let _ = std::fs::remove_file(pid_file());
            cx.quit();
            return;
        }
        cx.on_window_closed(|_, _| {
            let _ = std::fs::remove_file(pid_file());
            crate::pin::exit_now();
        })
        .detach();
        cx.activate(true);
    });
}

/// Opens Preferences, or brings it forward if it's open.
pub fn open(existing: Option<WindowHandle<Prefs>>, cx: &mut App) -> Option<WindowHandle<Prefs>> {
    cx.activate(true);
    if let Some(handle) = existing
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return Some(handle);
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(980.), px(680.)), cx))),
        titlebar: Some(gpui::TitlebarOptions { title: Some("Managr Preferences".into()), appears_transparent: true, ..Default::default() }),
        ..Default::default()
    };
    let handle = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| {
                // Re-check permissions while open, and follow light and dark.
                cx.spawn(async |this, cx| {
                    loop {
                        cx.background_executor().timer(RECHECK).await;
                        let done = this
                            .update(cx, |prefs: &mut Prefs, cx| {
                                if prefs.section == Section::Permissions {
                                    prefs.checked = None;
                                    cx.notify();
                                }
                            })
                            .is_err();
                        if done {
                            break;
                        }
                    }
                })
                .detach();
                cx.observe_window_appearance(window, |_, window, cx| {
                    crate::ui::follow_appearance(window);
                    cx.notify();
                })
                .detach();
                Prefs {
                    section: Section::Mods,
                    perms: Vec::new(),
                    checked: None,
                    at_launch: Vec::new(),
                    selected: "rail".into(),
                    editor: None,
                    editing: None,
                    loaded: String::new(),
                    loaded_at: None,
                    drafts: Default::default(),
                    note: None,
                }
            })
        })
        .ok()?;
    Some(handle)
}
