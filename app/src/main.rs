//! Managr: signal management for macOS. At launch it starts the window
//! reader, the signal bus and the background chores, and opens the rail, a mod (mods/rail) in a window of its own that places itself on an
//! edge of the screen. Everything visible is a mod (mods/); Rust gives
//! them facts and verbs.

mod agents;
mod assets;
mod background;
mod broker;
mod bus;
mod calendar;
mod capture;
mod check;
mod cleanup;
mod core;
mod dock;
mod dock_hide;
mod embed;
mod helper_app;
mod herdr_compat;
mod icons;
mod order;
mod palette;
mod paths;
mod permissions;
mod prefs;
mod pin;
mod pinned;
mod surface;
mod tile;
mod state;
mod settings;
mod setup;
mod tabs;
mod theme;
mod menubar;
mod privileged;
mod public_ip;
mod script_check;
mod mods;
mod network;
mod wifi;
mod windows;
mod ui;
mod shot;
mod install;
mod launchable;
mod new_mod;
mod open_url;
mod zone;

use gpui::App;

/// What `managr help` prints.
const USAGE: &str = "Managr: signal management for macOS.

usage:
  managr                       start Managr (open /Applications/Managr.app instead)
  managr check <mod folder>    check a mod: load and render it once (--place, --props, --wait)
  managr check <theme.json>    check a theme file
  managr shot [file.png]       save a PNG of what the running Managr draws (--mod <name>; once pictures are on in Preferences)
  managr open <mod>            open a launchable mod's tile (as managr://open/<mod> does)
  managr signal put|done|ls    send signals to the running Managr
  managr --skill               the guide for a coding agent writing mods
  managr help                  this";

/// Managr was called marmot, then Sidestep: move their folders over once.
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
    // Your mods and their storage moved from Application Support into
    // ~/.config/managr (decision 0034).
    paths::move_to_config_now();
    // Mod storage from when mods were widgets (~/.config/managr/widgets).
    let (old, new) = (home.join(".config/managr/widgets"), paths::storage_dir());
    let old_real = std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
    if old_real && std::fs::symlink_metadata(&new).is_err() {
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("managr: cannot move {} to {}: {e}", old.display(), new.display());
        }
    }
}

fn main() {
    // `Managr --tile <plugin>`: the plugin alone in an ordinary window
    // (no rail).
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
    // `managr check <mod folder>`: loads and renders a mod once, without
    // Managr running, and exits nonzero with what's wrong (check.rs).
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "check"
    {
        std::process::exit(check::run(rest));
    }
    // `managr --bundle-types <mods folder>`: bundle.sh, before signing,
    // writes the editor files herdr's runtime would write into each built-in
    // mod on load, so loading them never writes into the signed app
    // (mods/folder.rs, write_editor_files).
    if let [_, flag, dir] = std::env::args().collect::<Vec<_>>().as_slice()
        && flag == "--bundle-types"
    {
        match mods::write_editor_files(std::path::Path::new(dir)) {
            Ok(written) => {
                for p in written {
                    println!("{}", p.display());
                }
                return;
            }
            Err(e) => {
                eprintln!("managr: {e}");
                std::process::exit(1);
            }
        }
    }
    // `managr --public-ip`: asks Cloudflare once, as publicIP() does, and
    // prints whether it answered and the address's family, never the
    // address. For checking the request from a build; not in the help.
    // Before anything else runs, so it writes nothing.
    if std::env::args().nth(1).as_deref() == Some("--public-ip") {
        match public_ip::ask() {
            Ok(ip) => println!("public IP: answered ({})", if ip.is_ipv4() { "IPv4" } else { "IPv6" }),
            Err(e) => println!("public IP: failed ({e})"),
        }
        return;
    }
    // `managr --skill`: the guide for an agent writing mods (SKILL.md).
    if std::env::args().nth(1).as_deref() == Some("--skill") {
        print!("{}", include_str!("SKILL.md"));
        return;
    }
    // `managr shot [file.png] [--mod <name>]`: a PNG of what the running
    // Managr draws (shot.rs).
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "shot"
    {
        std::process::exit(shot::command(rest));
    }
    // `managr help`: what the command does.
    if matches!(std::env::args().nth(1).as_deref(), Some("help" | "--help" | "-h")) {
        println!("{USAGE}");
        return;
    }
    // `managr signal …`: sends to the running Managr's bus, then exits.
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "signal"
    {
        std::process::exit(bus::command(rest));
    }
    // `managr open <mod>`: a launchable mod's tile, through the running
    // Managr (started if it isn't), as managr://open/<mod> (open_url.rs).
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "open"
    {
        std::process::exit(open_url::command(rest));
    }
    // A tile's app opened with no arguments (Spotlight, Finder, the rail):
    // the mod its Info.plist names, never a second Managr.
    if std::env::args().skip(1).all(|a| a.starts_with("-psn_"))
        && let Some(plugin) = tile::launched()
    {
        tile::run_launched(plugin);
        return;
    }
    // Any other helper app opened by hand (a mod's helper, double-clicked)
    // isn't Managr either: it quits.
    if mods::helpers_managr().is_some() {
        eprintln!("managr: this helper app opens only from Managr: quitting");
        return;
    }
    move_old_config();
    // First launch (no record that setup ran, nothing an earlier Managr
    // left): setup opens once the rail is up. Decided before the
    // migrations below, which write settings and state on a fresh install
    // too. An existing install is recorded as set up (setup.rs).
    let first_launch = setup::at_launch();
    // The rail's settings moved from state.json to settings.json (spec 0.2).
    settings::migrate();
    // So did routes (into the rail's and popovers' settings) and switched-off mods.
    mods::migrate();
    // `managr shot` is off by default now (decision 0047): an install that
    // already has the Agent Skill or the command keeps it on, once.
    shot::migrate();
    // The mod guide, type files and CLAUDE.md in ~/.config/managr, fresh
    // from this Managr (mods/folder.rs).
    mods::write_guide_now();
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
    // Launchable mods' apps in ~/Applications/Managr, kept in step.
    launchable::start();
    // Helper apps nothing uses now (old built-ins', gone mods' tiles), to
    // the Trash.
    cleanup::start();
    // An accessory app: no Dock icon, not in ⌘-Tab (GPUI would make it a
    // regular one as launch finishes). Tiles and Preferences, their own
    // processes, are regular apps under their own names and icons.
    let app = gpui_platform::application().with_activation_policy(gpui::ActivationPolicy::Accessory).with_assets(assets::Assets);
    // managr://open/<mod> links (open_url.rs: that, and nothing else).
    app.on_open_urls(open_url::handle);
    app.run(move |cx: &mut App| {
        // Pinned apps, the first time: from the Dock (or pinned.toml).
        pinned::load();
        // Resize arrows and the like over the rail, though Managr is never
        // the active app.
        pin::allow_background_cursor();
        // Managr's own window reader (Accessibility, on rift-sys).
        windows::start();
        // What Managr does whatever draws: the menu bar, mods' requests,
        // signals settling.
        background::start(cx);
        // The theme in use, followed live (its setting and file).
        ui::watch_theme(cx);
        // The rail: a mod in a window of its own, that places itself.
        surface::open("rail".into(), surface::Options::default(), surface::next_id(), cx);
        // Any other mods in windows of their own (named in MANAGR_SURFACES).
        surface::open_from_env(cx);
        // Setup, beside the rail, on first launch.
        if first_launch {
            setup::open(None, cx);
        }
    });
}
