//! Managr: signal management for macOS. At launch it starts the window
//! engine (Rift), the signal bus and the background chores, and opens the
//! rail, a mod (mods/rail) in a window of its own that places itself on an
//! edge of the screen. Everything visible is a mod (mods/); Rust gives
//! them facts and verbs.

mod agents;
mod assets;
mod background;
mod broker;
mod bus;
mod calendar;
mod capture;
mod core;
mod dock;
mod dock_hide;
mod embed;
mod helper_app;
mod herdr_compat;
mod icons;
mod last_space;
mod order;
mod palette;
use palette::p;
mod permissions;
mod prefs;
mod pin;
mod pinned;
mod spaces;
mod surface;
mod tile;
mod state;
mod settings;
mod tabs;
mod menubar;
mod privileged;
mod script_check;
mod mods;
mod network;
mod wifi;
mod windows;
mod wm;
mod ui;

use gpui::App;

/// Managr was called marmot, then Sidestep: move their folders over once,
/// and point Rift's rules for Managr's own windows at the new bundle id.
fn move_old_config() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let moves = [
        (home.join(".config/sidestep"), home.join(".config/managr")),
        (home.join(".config/marmot"), home.join(".config/managr")),
        (home.join("Library/Application Support/Sidestep"), mods::support()),
    ];
    for (old, new) in moves {
        if old.is_dir() && !new.exists() {
            if let Err(e) = std::fs::rename(&old, &new) {
                eprintln!("managr: cannot move {} to {}: {e}", old.display(), new.display());
            }
        }
    }
    let rift = spaces::rift_config();
    if let Ok(text) = std::fs::read_to_string(&rift) {
        let new = spaces::renamed_rules(&text);
        if new != text {
            let _ = settings::write_atomic(&rift, &new);
        }
    }
    // Mod storage moved to Application Support when widgets became mods.
    let (old, new) = (home.join(".config/managr/widgets"), mods::support().join("storage"));
    if old.is_dir() && !new.exists() {
        let _ = std::fs::create_dir_all(mods::support());
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("managr: cannot move {} to {}: {e}", old.display(), new.display());
        }
    }
}

fn main() {
    // Rift's crash-recovery helper re-runs this executable.
    rift_wm::embed::handle_recovery_arg();
    // `Managr --tile <plugin>`: the plugin alone in an ordinary window,
    // for Rift to tile among app windows (no rail, no second Rift).
    if let [_, flag, plugin, ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && flag == "--tile"
    {
        tile::run(plugin.clone());
        return;
    }
    // `managr --broker <mod> <pid>`: a mod's helper app, doing what macOS
    // asks permission for on the mod's behalf (broker.rs).
    if let [_, flag, id, parent, ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && flag == "--broker"
    {
        broker::run(id, parent.parse().unwrap_or(0));
        return;
    }
    // `managr signal …`: sends to the running Managr's bus, then exits.
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "signal"
    {
        std::process::exit(bus::command(rest));
    }
    move_old_config();
    // The rail's settings moved from state.json to settings.json (spec 0.2).
    settings::migrate();
    // So did routes (into the rail's and popovers' settings) and switched-off mods.
    mods::migrate();
    // `managr --tabs <bundle id>`: print a browser's tabs and how long reading took.
    let args: Vec<String> = std::env::args().collect();
    // `managr --agents`: print the first agent lists herdr-core gives.
    if args.get(1).map(String::as_str) == Some("--agents") {
        let rx = agents::watch();
        for _ in 0..2 {
            match rx.recv_blocking() {
                Ok(list) => println!("{} agents: {:?}", list.len(), list.iter().map(|a| (&a.terminal, &a.name, &a.folder)).collect::<Vec<_>>()),
                Err(e) => println!("closed: {e}"),
            }
        }
        return;
    }
    // `managr --windows`: what each step of reading windows finds, then what
    // the reader found over a few seconds (per app: how many, minimized,
    // main; no titles). Run it as the app (`open -n -g -W --stdout <file>
    // /Applications/Managr.app --args --windows`): run directly, it lacks
    // Accessibility.
    if args.get(1).map(String::as_str) == Some("--windows") {
        windows::diagnose();
        windows::start();
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let list = windows::latest();
            let mut per: Vec<(String, usize, usize, bool)> = Vec::new();
            for w in list.iter() {
                match per.iter_mut().find(|p| p.0 == w.bundle) {
                    Some(p) => {
                        p.1 += 1;
                        p.2 += w.minimized as usize;
                        p.3 |= w.main;
                    }
                    None => per.push((w.bundle.clone(), 1, w.minimized as usize, w.main)),
                }
            }
            println!("{} windows in {} apps", list.len(), per.len());
            for (bundle, n, minimized, main) in &per {
                println!("  {bundle}: {n} ({minimized} minimized){}", if *main { ", main known" } else { "" });
            }
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--tabs") {
        let bundle = args.get(2).map(String::as_str).unwrap_or("com.apple.Safari");
        let start = std::time::Instant::now();
        match tabs::list(bundle) {
            Ok(list) => {
                let active = list.iter().filter(|t| t.active).count();
                println!("{} tabs ({active} active) in {:?}", list.len(), start.elapsed());
                for t in list.iter().take(3) {
                    println!("  [{}:{}] {} — {}", t.window, t.index, t.title, t.url);
                }
            }
            Err(e) => println!("error: {e}"),
        }
        return;
    }
    // The signal bus: anything can tell the rail what wants you.
    bus::serve();
    // Built-in mods' calls from tiles, made with Managr's permissions.
    broker::serve_managr();
    dock::probe();
    // An accessory app: no Dock icon, not in ⌘-Tab (GPUI would make it a
    // regular one as launch finishes). Tiles and Preferences, their own
    // processes, are regular apps under their own names and icons.
    gpui_platform::application()
        .with_activation_policy(gpui::ActivationPolicy::Accessory)
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
        let spaces = spaces::load();
        if let Err(e) = spaces::sync_rift_config(&spaces) {
            eprintln!("managr: cannot update Rift's config: {e}");
        }
        spaces::ensure_tile_rule();
        // Pinned apps, the first time: from the Dock (or pinned.toml).
        pinned::load();
        // Resize arrows and the like over the rail, though Managr is never
        // the active app.
        pin::allow_background_cursor();
        // Managr's own window reader (Accessibility, on rift-sys), whatever
        // the window engine does.
        windows::start();
        let wm_started = wm::start();
        if let Err(e) = &wm_started {
            eprintln!("managr: window engine not started: {e}");
        }
        // What Managr does whatever draws: the menu bar, mods' requests,
        // the window engine's facts, signals settling.
        background::start(wm_started.is_ok(), cx);
        // The rail: a mod in a window of its own, that places itself.
        surface::open("rail".into(), surface::Options::default(), surface::next_id(), cx);
        // Any other mods in windows of their own (named in MANAGR_SURFACES).
        surface::open_from_env(cx);
    });
}
