//! The Preferences window: a sidebar of sections. General (the rail's side,
//! width, labels), Permissions (each with its status and the System Settings
//! page that changes it), and Mods (what's installed and where it goes).
//!
//! Native, not a mod: it has to work when a mod is broken, and it reads and
//! changes things mods can't.

use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Bounds, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, WeakEntity, Window, WindowBounds, WindowHandle, WindowOptions, div, px, size,
};

use crate::{Rail, assets, items, mods, palette::p, permissions};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Spaces,
    Places,
    Permissions,
    Mods,
}

impl Section {
    const ALL: [Section; 4] = [Section::Spaces, Section::Places, Section::Permissions, Section::Mods];

    fn title(self) -> &'static str {
        match self {
            Section::Spaces => "Spaces",
            Section::Places => "Places",
            Section::Permissions => "Permissions",
            Section::Mods => "Mods",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Spaces => "layout-grid",
            Section::Places => "panels-top-left",
            Section::Permissions => "shield-check",
            Section::Mods => "blocks",
        }
    }
}

/// Which "add an app" list is open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    /// Apps to always open in this space.
    Space(usize),
    /// Apps to pin.
    Pinned,
    /// Apps to add to a place's routes.
    Place(mods::Place),
}

/// An app's name from its bundle id: running, else installed, else the id.
fn app_name(bundle: &str) -> String {
    crate::pin::running_apps()
        .into_iter()
        .find(|(_, b)| b == bundle)
        .map(|(n, _)| n)
        .or_else(|| crate::pin::app_path(bundle).and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())))
        .unwrap_or_else(|| bundle.to_string())
}

pub struct Prefs {
    rail: WeakEntity<Rail>,
    section: Section,
    picker: Option<Picker>,
    /// The route whose mod list is open (place, index in the routes file).
    choosing: Option<(mods::Place, usize)>,
    perms: Vec<permissions::Permission>,
    checked: Option<Instant>,
    /// settings.json, being edited on the Mods page; made when first shown.
    editor: Option<gpui::Entity<gpui_base::input::EditorState>>,
    /// After Save: saved, or what's wrong with the text.
    editor_note: Option<Result<(), String>>,
}

/// How often the Permissions section re-checks (changes made in System
/// Settings show up without reopening).
const RECHECK: Duration = Duration::from_secs(2);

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
                        prefs.picker = None;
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

    /// The rail's own settings, shown on its entry in Mods. The rail is a
    /// mod by the model, though still built in: it can't be turned off, since
    /// it's how Sidestep is reached.
    fn rail_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(rail) = self.rail.upgrade() else {
            return div().child("Sidestep isn't running.").into_any_element();
        };
        let (labels, side, anchor, full, margin, shown) = {
            let r = rail.read(cx);
            (r.pinned, r.side(), r.anchor, r.length.is_none(), r.margin as u32, !r.rail_hidden)
        };
        use items::{Anchor, Side};
        let bottom = side == Side::Bottom;
        // Only the switch itself flips a setting, not the whole row: a stray
        // click near it shouldn't move the rail.
        let setting = |id: &str, title: &str, why: &str, on: bool, action: items::Do, cx: &mut Context<Self>| {
            let rail = rail.downgrade();
            let toggle = div().id(SharedString::from(format!("{id}-switch"))).child(crate::switch(on)).on_click(cx.listener(move |_, _, _, cx| {
                let action = action.clone();
                let _ = rail.update(cx, |rail, cx| rail.run(&action, cx));
                cx.notify();
            }));
            Self::row(id.into(), title.into(), why.to_string(), toggle)
        };
        // Along a side: top, middle, bottom. Along the bottom: left, center,
        // right.
        let (a, b, c) = if bottom { ("Left", "Center", "Right") } else { ("Top", "Middle", "Bottom") };
        div()
            .flex()
            .flex_col()
            .pl(px(28.))
            .child(setting("shown", "Show the rail", "Sidestep stays in the menu bar either way", shown, items::Do::ToggleRail, cx))
            .child(Self::row(
                "side".into(),
                "Edge".into(),
                "Which edge of the screen it sits on",
                self.segmented(
                    "side",
                    vec![
                        ("Left", side == Side::Left, items::Do::SetSide(Side::Left)),
                        ("Bottom", bottom, items::Do::SetSide(Side::Bottom)),
                        ("Right", side == Side::Right, items::Do::SetSide(Side::Right)),
                    ],
                    cx,
                ),
            ))
            .child(Self::row(
                "anchor".into(),
                "Position".into(),
                "Where along the edge it sits when it's shorter than the edge",
                self.segmented(
                    "anchor",
                    vec![
                        (a, anchor == Anchor::Start, items::Do::SetAnchor(Anchor::Start)),
                        (b, anchor == Anchor::Center, items::Do::SetAnchor(Anchor::Center)),
                        (c, anchor == Anchor::End, items::Do::SetAnchor(Anchor::End)),
                    ],
                    cx,
                ),
            ))
            .child(setting(
                "full",
                "Fill the edge",
                "Off, drag the rail's free end to size it; apps scroll when they don't fit",
                full,
                items::Do::SetLength(if full { Some(480.) } else { None }),
                cx,
            ))
            .when(!bottom, |el| {
                el.child(Self::row(
                    "width".into(),
                    "Width".into(),
                    "Wide shows names beside icons. You can also drag the rail's inner edge",
                    self.segmented(
                        "width",
                        vec![
                            ("Narrow", !labels, items::Do::SetRailWidth(items::RailWidth::Narrow)),
                            ("Wide", labels, items::Do::SetRailWidth(items::RailWidth::Wide)),
                        ],
                        cx,
                    ),
                ))
            })
            .child(Self::row(
                "margin".into(),
                "Spacing".into(),
                "Space between the rail and the screen's edges, in points",
                self.segmented(
                    "margin",
                    vec![
                        ("None", margin == 0, items::Do::SetMargin(0)),
                        ("5", margin == 5, items::Do::SetMargin(5)),
                        ("10", margin == 10, items::Do::SetMargin(10)),
                        ("15", margin == 15, items::Do::SetMargin(15)),
                    ],
                    cx,
                ),
            ))
            .into_any_element()
    }

    /// A sub-section heading within a page, with an icon.
    fn subheading(icon: &str, title: &str, why: &str) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_3()
            .pt_4()
            .pb_1()
            .child(assets::icon(icon).size_4().text_color(p().muted))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                    .child(div().text_xs().text_color(p().muted).child(why.to_string())),
            )
    }

    /// A place's routes, editable: which apps, the mod they get (a button
    /// that opens the list of mods), and a trash can. "All other apps" can
    /// be changed but not removed. Then "Add app…".
    fn route_rows(&self, place: mods::Place, default: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        let routes = mods::editable(place);
        let all_mods: Vec<(String, String)> = mods::names()
            .into_iter()
            .filter(|n| !mods::is_host(n))
            .filter(|n| mods::is_enabled(n))
            .map(|n| (n.clone(), mods::title(&n).unwrap_or(n)))
            .collect();
        let key = match place {
            mods::Place::Rail => "rail",
            mods::Place::Popover => "popover",
        };
        div()
            .flex()
            .flex_col()
            .pl(px(28.))
            .children(routes.into_iter().map(|r| {
                let what = match &r.chosen {
                    Some(m) => mods::title(m).unwrap_or_else(|| m.clone()),
                    None => default.to_string(),
                };
                let index = r.index;
                let open = self.choosing == Some((place, index));
                let row = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .child(div().flex_1().min_w_0().text_xs().text_color(p().fg).child(r.apps.clone()))
                    .child(Self::button(format!("{key}-mod-{index}"), &format!("{what} ▾")).on_click(cx.listener(move |prefs, _, _, cx| {
                        prefs.choosing = if prefs.choosing == Some((place, index)) { None } else { Some((place, index)) };
                        cx.notify();
                    })))
                    .when(!r.catch_all, |el| {
                        el.child(Self::icon_button(format!("{key}-remove-{index}"), "trash-2").on_click(cx.listener(move |prefs, _, _, cx| {
                            mods::remove_route(place, index);
                            prefs.choosing = None;
                            prefs.refresh_rail(cx);
                        })))
                    });
                let choices = div().flex().flex_wrap().gap_1().pb_2().children(
                    std::iter::once((None, default.to_string()))
                        .chain(all_mods.iter().map(|(n, t)| (Some(n.clone()), t.clone())))
                        .map(|(choice, label)| {
                            let current = choice == r.chosen;
                            let id = format!("{key}-{index}-{}", choice.clone().unwrap_or_else(|| "default".into()));
                            Self::button(id, &label)
                                .when(current, |el| el.bg(p().wash(0.12)))
                                .on_click(cx.listener(move |prefs, _, _, cx| {
                                    mods::set_route(place, index, choice.clone());
                                    prefs.choosing = None;
                                    prefs.refresh_rail(cx);
                                }))
                        }),
                );
                div().flex().flex_col().border_b_1().border_color(p().border).child(row).when(open, |el| el.child(choices))
            }))
            .child(div().pt_2().child(Self::button(format!("{key}-add"), "Add app…").on_click(cx.listener(move |prefs, _, _, cx| {
                prefs.picker = if prefs.picker == Some(Picker::Place(place)) { None } else { Some(Picker::Place(place)) };
                cx.notify();
            }))))
            .when(self.picker == Some(Picker::Place(place)), |el| {
                el.child(self.app_picker_with(&[], move |bundle| (place, bundle), cx))
            })
    }

    /// Redraws the rail (routes changed: its mods may have too).
    fn refresh_rail(&self, cx: &mut Context<Self>) {
        let _ = self.rail.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    /// Like `app_picker`, for adding an app to a place's routes.
    fn app_picker_with(&self, except: &[String], pick: impl Fn(String) -> (mods::Place, String) + 'static, cx: &mut Context<Self>) -> impl IntoElement {
        let mut apps: Vec<(String, String)> = crate::pin::running_apps().into_iter().filter(|(_, b)| !except.contains(b)).collect();
        apps.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        let pick = std::rc::Rc::new(pick);
        let add = |place: mods::Place, bundle: String, prefs: &mut Prefs, cx: &mut Context<Prefs>| {
            mods::add_route(place, &bundle);
            prefs.picker = None;
            prefs.refresh_rail(cx);
        };
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .py_2()
            .children(apps.into_iter().map(|(name, bundle)| {
                let pick = pick.clone();
                Self::button(format!("place-pick-{bundle}"), &name).on_click(cx.listener(move |prefs, _, _, cx| {
                    let (place, bundle) = pick(bundle.clone());
                    add(place, bundle, prefs, cx);
                }))
            }))
            .child(Self::button("place-pick-other".into(), "Other…").on_click(cx.listener(move |_, _, _, cx| {
                let pick = pick.clone();
                let chosen = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose".into()) });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(paths))) = chosen.await else { return };
                    let Some((_, bundle)) = paths.first().and_then(|p| crate::pin::app_at(p)) else { return };
                    let _ = this.update(cx, |prefs, cx| {
                        let (place, bundle) = pick(bundle);
                        add(place, bundle, prefs, cx);
                    });
                })
                .detach();
            })))
    }

    /// Places: where mods show up. The rail (and its settings), popovers,
    /// tiles.
    fn places(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles: Vec<(String, i32)> = self
            .rail
            .upgrade()
            .map(|r| {
                r.read(cx)
                    .workspaces
                    .iter()
                    .flat_map(|w| &w.windows)
                    .filter(|x| x.bundle_id.as_deref() == Some(crate::pin::SIDESTEP))
                    .map(|x| (x.title.trim_start_matches("Sidestep · ").to_string(), x.id.pid))
                    .collect()
            })
            .unwrap_or_default();
        let launch = mods::launchable();
        div()
            .flex()
            .flex_col()
            .child(Self::heading("Places"))
            .child(div().text_xs().text_color(p().muted).child("Where mods show up, and which mod each app gets. The first matching row wins."))
            .child(Self::subheading("panel-right", "Rail", "Spaces and apps at the screen's edge"))
            .child(self.rail_settings(cx))
            .child(div().pl(px(28.)).pt_2().text_xs().text_color(p().muted).child("In place of an app's icon:"))
            .child(self.route_rows(mods::Place::Rail, "Its icon", cx))
            .child(Self::subheading("message-square", "Popovers", "What hovering an app shows, first match wins"))
            .child(self.route_rows(mods::Place::Popover, "Windows or tabs", cx))
            .child(Self::subheading("app-window", "Tiles", "Mods in a window of their own, among your windows"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pl(px(28.))
                    .when(tiles.is_empty(), |el| el.child(div().py_1p5().text_xs().text_color(p().muted).child("No tiles open.")))
                    .children(tiles.into_iter().map(|(title, pid)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .py_1p5()
                            .border_b_1()
                            .border_color(p().border)
                            .child(div().flex_1().text_xs().child(title))
                            .child(Self::button(format!("close-tile-{pid}"), "Close").on_click(cx.listener(move |prefs, _, _, cx| prefs.act(items::Do::CloseTile(pid), cx))))
                    }))
                    .when(!launch.is_empty(), |el| {
                        el.child(
                            div().flex().flex_wrap().gap_1().pt_2().children(launch.into_iter().map(|(name, title)| {
                                Self::button(format!("open-tile-{name}"), &format!("Open {title}")).on_click(move |_, _, _| crate::tile::open(&name))
                            })),
                        )
                    }),
            )
    }

    /// A small bordered button.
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

    /// A small icon button (move up, move down, remove).
    fn icon_button(id: String, icon: &str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(id))
            .flex_none()
            .size_6()
            .rounded_md()
            .flex()
            .items_center()
            .justify_center()
            .hover(|st| st.bg(p().wash(0.08)))
            .child(assets::icon(icon).size_3p5().text_color(p().muted))
    }

    /// Runs a rail action from Preferences.
    fn act(&self, action: items::Do, cx: &mut Context<Self>) {
        let _ = self.rail.update(cx, |rail, cx| rail.run(&action, cx));
        cx.notify();
    }

    /// Running apps not in `except`, by name: a list to pick from.
    fn app_picker(&self, except: &[String], pick: impl Fn(String) -> items::Do + 'static, cx: &mut Context<Self>) -> impl IntoElement {
        let mut apps: Vec<(String, String)> = crate::pin::running_apps().into_iter().filter(|(_, b)| !except.contains(b)).collect();
        apps.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        let pick = std::rc::Rc::new(pick);
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .py_2()
            .children(apps.into_iter().map(|(name, bundle)| {
                let pick = pick.clone();
                Self::button(format!("pick-{bundle}"), &name).on_click(cx.listener(move |prefs, _, _, cx| {
                    prefs.picker = None;
                    prefs.act(pick(bundle.clone()), cx);
                }))
            }))
            // Any installed app, not just running ones.
            .child(Self::button("pick-other".into(), "Other…").on_click(cx.listener(move |_, _, _, cx| {
                let pick = pick.clone();
                let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Choose".into()),
                });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(paths))) = chosen.await else { return };
                    let Some((_, bundle)) = paths.first().and_then(|p| crate::pin::app_at(p)) else { return };
                    let _ = this.update(cx, |prefs, cx| {
                        prefs.picker = None;
                        prefs.act(pick(bundle), cx);
                    });
                })
                .detach();
            })))
    }

    fn spaces(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(rail) = self.rail.upgrade() else {
            return div().child("Sidestep isn't running.").into_any_element();
        };
        let list = rail.read(cx).spaces.clone();
        let count = list.len();
        let assigned: Vec<String> = list.iter().flat_map(|s| s.apps.clone()).collect();
        div()
            .flex()
            .flex_col()
            .child(Self::heading("Spaces"))
            .child(
                div()
                    .text_xs()
                    .text_color(p().muted)
                    .pb_2()
                    .child("⌥ and a number switches to a space. Apps assigned to a space always open their windows there, however they're launched."),
            )
            .child(self.all_spaces(cx))
            .children(list.iter().enumerate().map(|(i, space)| {
                let icon = if assets::has_icon(&space.icon) { space.icon.clone() } else { "circle".into() };
                let controls = div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .when(i > 0, |el| el.child(Self::icon_button(format!("space-up-{i}"), "chevron-up").on_click(cx.listener(move |prefs, _, _, cx| prefs.act(items::Do::MoveSpace(i, -1), cx)))))
                    .when(i + 1 < count, |el| el.child(Self::icon_button(format!("space-down-{i}"), "chevron-down").on_click(cx.listener(move |prefs, _, _, cx| prefs.act(items::Do::MoveSpace(i, 1), cx)))))
                    .when(count > 1, |el| el.child(Self::icon_button(format!("space-remove-{i}"), "trash-2").on_click(cx.listener(move |prefs, _, _, cx| prefs.act(items::Do::RemoveSpace(i), cx)))));
                let apps = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .pl(px(28.))
                    .pb_2()
                    .children(space.apps.iter().map(|bundle| {
                        let b = bundle.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .pl_2()
                            .rounded_md()
                            .bg(p().wash(0.06))
                            .text_xs()
                            .child(app_name(bundle))
                            .child(Self::icon_button(format!("unassign-{i}-{bundle}"), "x").on_click(cx.listener(move |prefs, _, _, cx| {
                                prefs.act(items::Do::UnassignApp { space: i, bundle: b.clone() }, cx)
                            })))
                    }))
                    .child(Self::button(format!("assign-{i}"), "Assign app…").on_click(cx.listener(move |prefs, _, _, cx| {
                        prefs.picker = if prefs.picker == Some(Picker::Space(i)) { None } else { Some(Picker::Space(i)) };
                        cx.notify();
                    })));
                div()
                    .flex()
                    .flex_col()
                    .border_b_1()
                    .border_color(p().border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .py_2()
                            .child(assets::icon(&icon).size_4().text_color(p().muted))
                            .child(div().flex_1().text_sm().child(space.name.clone()))
                            .child(div().text_xs().text_color(p().dim).child(format!("⌥{}", i + 1)))
                            .child(controls),
                    )
                    .child(apps)
                    .when(self.picker == Some(Picker::Space(i)), |el| {
                        el.child(div().pl(px(28.)).child(self.app_picker(&assigned, move |bundle| items::Do::AssignApp { space: i, bundle }, cx)))
                    })
            }))
            .when(count < 9, |el| {
                el.child(div().pt_3().child(Self::button("add-space".into(), "Add space").on_click(cx.listener(|prefs, _, _, cx| prefs.act(items::Do::AddSpace, cx)))))
            })
            .into_any_element()
    }

    /// All Spaces: the pinned apps, shown in the rail in every space. First
    /// in the Spaces list; it can't be removed or moved.
    fn all_spaces(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(rail) = self.rail.upgrade() else { return div().into_any_element() };
        let list = rail.read(cx).pinned_apps.clone();
        let bundles: Vec<String> = list.iter().map(|a| a.bundle.clone()).collect();
        let apps = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .pl(px(28.))
            .pb_2()
            .children(list.into_iter().map(|app| {
                let b = app.bundle.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl_2()
                    .rounded_md()
                    .bg(p().wash(0.06))
                    .text_xs()
                    .child(app.name.clone())
                    .child(Self::icon_button(format!("unpin-{}", app.bundle), "x").on_click(cx.listener(move |prefs, _, _, cx| prefs.act(items::Do::Unpin(b.clone()), cx))))
            }))
            .child(Self::button("add-pinned".into(), "Add app…").on_click(cx.listener(|prefs, _, _, cx| {
                prefs.picker = if prefs.picker == Some(Picker::Pinned) { None } else { Some(Picker::Pinned) };
                cx.notify();
            })));
        div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(p().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .py_2()
                    .child(assets::icon("layers").size_4().text_color(p().muted))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().child("All Spaces"))
                            .child(div().text_xs().text_color(p().muted).child("Pinned apps show in every space.")),
                    ),
            )
            .child(apps)
            .when(self.picker == Some(Picker::Pinned), |el| {
                el.child(div().pl(px(28.)).child(self.app_picker(&bundles, |bundle| items::Do::Pin { name: app_name(&bundle), bundle }, cx)))
            })
            .into_any_element()
    }

    /// Narrow · Wide.
    /// One choice among a few (Width, Side): each option's label, whether
    /// it's the current one, and what choosing it does.
    fn segmented(&self, id: &str, options: Vec<(&'static str, bool, items::Do)>, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .p_0p5()
            .gap_0p5()
            .rounded_lg()
            .bg(p().wash(0.06))
            .children(options.into_iter().map(|(name, on, action)| {
                let rail = self.rail.clone();
                div()
                    .id(SharedString::from(format!("{id}-{name}")))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .text_xs()
                    .text_color(if on { p().fg } else { p().muted })
                    .when(on, |el| el.bg(p().column).shadow_sm())
                    .hover(|st| st.text_color(p().fg))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let _ = rail.update(cx, |rail, cx| rail.run(&action, cx));
                        cx.notify();
                    }))
                    .child(name)
            }))
    }

    fn permissions(&mut self) -> impl IntoElement {
        if self.checked.is_none_or(|t| t.elapsed() >= RECHECK) {
            self.perms = permissions::all();
            self.checked = Some(Instant::now());
        }
        div()
            .flex()
            .flex_col()
            .child(Self::heading("Permissions"))
            .child(
                div()
                    .text_xs()
                    .text_color(p().muted)
                    .pb_2()
                    .child("macOS asks the first time Sidestep needs each one. Changes made in System Settings show here."),
            )
            .children(self.perms.clone().into_iter().map(|perm| {
                let allowed = perm.status == permissions::Status::Allowed;
                let url = perm.settings_url;
                let status = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(if allowed { p().muted } else { p().fg })
                            .child(perm.status.label()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("open-{}", perm.title)))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .border_1()
                            .border_color(p().border)
                            .text_xs()
                            .text_color(p().fg)
                            .hover(|st| st.bg(p().wash(0.08)))
                            .on_click(move |_, _, _| permissions::open_settings(url))
                            .child("Open Settings"),
                    );
                Self::row(format!("perm-{}", perm.title), perm.title.clone(), perm.why, status)
            }))
    }

    /// The settings editor: settings.json as text, saved when it's valid.
    fn settings_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self
            .editor
            .get_or_insert_with(|| {
                let state = cx.new(|cx| gpui_base::input::EditorState::new(window, cx).line_number(true).soft_wrap(true));
                state.update(cx, |st, cx| st.set_value(crate::settings::text(), window, cx));
                state
            })
            .clone();
        let note = match &self.editor_note {
            Some(Ok(())) => div().text_xs().text_color(p().muted).child("Saved. Changes apply within a second."),
            Some(Err(e)) => div().text_xs().text_color(gpui::rgb(0xe5484d)).child(e.clone()),
            None => div().text_xs().text_color(p().dim).child("Only what you change from a mod's defaults belongs here."),
        };
        let (save, revert) = (editor.clone(), editor.clone());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(240.))
                    .rounded_md()
                    .border_1()
                    .border_color(p().border)
                    .bg(p().wash(0.03))
                    .overflow_hidden()
                    .text_xs()
                    .child(gpui_base::input::Editor::new(&editor)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(note))
                    .child(Self::button("settings-revert".into(), "Revert").on_click(cx.listener(move |prefs, _, window, cx| {
                        revert.update(cx, |st, cx| st.set_value(crate::settings::text(), window, cx));
                        prefs.editor_note = None;
                        cx.notify();
                    })))
                    .child(Self::button("settings-save".into(), "Save").on_click(cx.listener(move |prefs, _, _, cx| {
                        let text = save.read(cx).value().to_string();
                        prefs.editor_note = Some(crate::settings::save_text(&text));
                        cx.notify();
                    }))),
            )
    }

    fn mods(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = mods::names();
        let rail = self.rail.clone();
        let editor = self.settings_editor(window, cx);
        div()
            .flex()
            .flex_col()
            .child(Self::heading("Mods"))
            .child(div().text_xs().text_color(p().muted).pb_2().child("Settings for every mod, in ~/.config/sidestep/settings.json: one block per mod, by its name."))
            .child(editor)
            .child(div().pt_4().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).child("Installed"))
            .child(
                div()
                    .id("reveal-mods")
                    .text_xs()
                    .text_color(p().muted)
                    .pb_2()
                    .hover(|st| st.text_color(p().fg))
                    .on_click(|_, _, _| {
                        let dir = mods::user_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::process::Command::new("open").arg(&dir).spawn();
                    })
                    .child("Your mods go in ~/Library/Application Support/Sidestep/mods. Open the folder ›"),
            )
            .children(names.into_iter().map(|name| {
                let title = mods::title(&name).unwrap_or_else(|| name.clone());
                let built_in = mods::builtin_dir().join(&name).join("mod.json").is_file();
                let source = match (mods::is_yours(&name), built_in) {
                    (true, true) => "Your copy of a built-in mod",
                    (true, false) => "Yours",
                    _ => "Built in",
                };
                let host = mods::is_host(&name);
                let mut notes = vec![source.to_string()];
                if mods::is_service(&name) {
                    // The window manager: settings, nothing drawn.
                    notes.push("Runs without drawing anything".into());
                } else if host {
                    // A place others go: its mod.json sets only its look.
                    notes.push("A place mods go; its surface sets how it looks".into());
                }
                if let Some(v) = mods::newer_spec(&name) {
                    notes.push(format!("Written for mod spec {v}, newer than this Sidestep"));
                }
                if let Some(stack) = mods::stack(&name) {
                    notes.push(format!("Made of {}", stack.join(", ")));
                }
                let places = mods::placements(&name);
                if !places.is_empty() {
                    notes.push(places.join("; "));
                }
                let icon = mods::icon(&name).filter(|i| assets::has_icon(i)).unwrap_or_else(|| "blocks".into());
                let on = mods::is_enabled(&name);
                // Opening mods as tiles is in Places › Tiles.
                let opens = false;
                let open_name = name.clone();
                let control = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(opens, |el| {
                        el.child(
                            div()
                                .id(SharedString::from(format!("open-mod-{name}")))
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .border_1()
                                .border_color(p().border)
                                .text_xs()
                                .text_color(p().fg)
                                .hover(|st| st.bg(p().wash(0.08)))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    crate::tile::open(&open_name);
                                })
                                .child("Open"),
                        )
                    })
                    .child(assets::icon(&icon).size_4().text_color(p().muted))
                    // Hosts can't be switched off: they're how Sidestep is reached.
                    .when(!host, |el| el.child(crate::switch(on)));
                let rail = rail.clone();
                let schema = mods::settings_schema(&name);
                let keys = (!schema.is_empty()).then(|| {
                    div().flex().flex_col().pl(px(28.)).pb_2().children(schema.into_iter().map(|(key, what, default)| {
                        div()
                            .flex()
                            .gap_2()
                            .text_xs()
                            .child(div().flex_none().font_family("Menlo").text_color(p().fg).child(key))
                            .child(div().flex_1().min_w_0().text_color(p().muted).child(format!("{what} · default {default}")))
                    }))
                });
                div().flex().flex_col().child(Self::row(format!("mod-{name}"), title, format!("{} · in settings.json as \"{name}\"", notes.join(" · ")), control).on_click(cx.listener(move |_, _, _, cx| {
                    if host {
                        return;
                    }
                    mods::set_enabled(&name, !on);
                    // The rail redraws with the mod on or off.
                    let _ = rail.update(cx, |_, cx| cx.notify());
                    cx.notify();
                })))
                .children(keys)
            }))
    }
}

impl Render for Prefs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.section {
            Section::Spaces => self.spaces(cx).into_any_element(),
            Section::Places => self.places(cx).into_any_element(),
            Section::Permissions => self.permissions().into_any_element(),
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
                // (a long description, a row of app buttons) and runs past the
                // window instead of wrapping.
                div()
                    .id("prefs-content")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .px_6()
                    .pt(px(40.))
                    .pb_6()
                    .child(div().w_full().min_w_0().child(content)),
            )
    }
}

/// Opens Preferences, or brings it forward if it's open.
pub fn open(rail: WeakEntity<Rail>, existing: Option<WindowHandle<Prefs>>, cx: &mut App) -> Option<WindowHandle<Prefs>> {
    cx.activate(true);
    if let Some(handle) = existing
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return Some(handle);
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(620.), px(460.)), cx))),
        titlebar: Some(gpui::TitlebarOptions { title: Some("Sidestep Preferences".into()), appears_transparent: true, ..Default::default() }),
        ..Default::default()
    };
    let handle = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| {
                // Re-check permissions while open, and follow light and dark.
                cx.spawn(async |this, cx| {
                    loop {
                        cx.background_executor().timer(RECHECK).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                cx.observe_window_appearance(window, |_, window, cx| {
                    crate::follow_appearance(window);
                    cx.notify();
                })
                .detach();
                Prefs { rail, section: Section::Spaces, picker: None, choosing: None, perms: Vec::new(), checked: None, editor: None, editor_note: None }
            })
        })
        .ok()?;
    Some(handle)
}
