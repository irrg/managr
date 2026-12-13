//! What the rail listens to, started once with it: the window manager
//! (spaces and windows), herdr (for herdr's mods), the menu bar item,
//! herdr's agents, and a once-a-minute redraw for what reads the clock.

use super::*;

/// Whether Herdr's popover is open: herdr's picture is polled only then.
pub(crate) static HERDR_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Rail {
    pub(crate) fn start_services(wm_running: bool, cx: &mut Context<Self>) {
        if wm_running {
            Self::watch_wm(cx);
        }
        Self::watch_herdr(cx);
        Self::watch_menu_bar(cx);
        Self::watch_agents(cx);
        Self::tick_clock(cx);
    }

    /// Spaces and windows from the window manager, as they change.
    fn watch_wm(cx: &mut Context<Self>) {
        let rx = wm::watch();
        wm::remember_managed();
        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv().await {
                let alive = this.update(cx, |rail, cx| {
                    match update {
                        Ok(snapshot) => {
                            rail.workspaces = snapshot.workspaces;
                            rail.wm_status = None;
                            rail.last_space.observe(&rail.workspaces, pin::frontmost_bundle().as_deref());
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

    /// herdr's picture for herdr mods, read while Herdr's popover is open.
    fn watch_herdr(cx: &mut Context<Self>) {
        let (herdr_tx, herdr_rx) = async_channel::unbounded::<()>();
        std::thread::spawn(move || {
            loop {
                if HERDR_OPEN.load(std::sync::atomic::Ordering::Relaxed) && herdr_compat::poll() && herdr_tx.send_blocking(()).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(if HERDR_OPEN.load(std::sync::atomic::Ordering::Relaxed) { 1500 } else { 300 }));
            }
        });
        cx.spawn(async move |this, cx| {
            while herdr_rx.recv().await.is_ok() {
                if this.update(cx, |rail, cx| rail.mods.refresh("herdr:asks", cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Sidestep in the menu bar: a way in that doesn't need the rail. Made
    /// once launch has finished: made earlier, macOS never lays it out (it
    /// stays 0 points tall).
    fn watch_menu_bar(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let Some(menu_rx) = cx.update(|_| menubar::install()) else { return };
            while let Ok(command) = menu_rx.recv().await {
                let alive = this.update(cx, |rail, cx| match command {
                    menubar::Command::Preferences => rail.run(&items::Do::OpenPreferences, cx),
                    menubar::Command::ToggleRail => rail.run(&items::Do::ToggleRail, cx),
                    menubar::Command::SwitchSpace(i) => rail.run(&items::Do::SwitchSpace(i), cx),
                    menubar::Command::OpenTile(name) => rail.run(&items::Do::OpenTile(name), cx),
                    menubar::Command::Quit => cx.quit(),
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// herdr's agents and terminals, for Herdr's popover.
    fn watch_agents(cx: &mut Context<Self>) {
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
    }

    /// What shows how long ago something was redraws once a minute.
    fn tick_clock(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
