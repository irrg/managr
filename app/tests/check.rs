//! `managr check` against fixture mods: one that passes (and calls verbs that
//! must do nothing during a check), and broken ones, each failing with its
//! own error. Runs the built binary with HOME pointed at an empty folder, so
//! a check that read or wrote settings.json, state.json or the mods folder
//! would show up there.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
    home: PathBuf,
}

fn check(name: &str) -> Run {
    let home = std::env::temp_dir().join(format!("managr-check-home-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(fixture(name)).env("HOME", &home).output().unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        home,
    }
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files_under(&p));
        } else {
            out.push(p);
        }
    }
    out
}

#[test]
fn a_good_mod_passes_and_its_verbs_do_nothing() {
    let r = check("good");
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(r.stdout.contains("check passed"), "{}", r.stdout);
    for verb in ["raiseWindow", "openSurface", "setSetting", "request", "appleScript"] {
        assert!(r.stderr.contains(&format!("check: {verb}() does nothing during a check")), "{verb}: {}", r.stderr);
    }
    // Nothing written in the home folder: no settings.json, state.json,
    // storage or mods folder.
    assert_eq!(files_under(&r.home), Vec::<PathBuf>::new());
}

fn check_at(folder: &Path, tag: &str, home: Option<&Path>) -> Run {
    let home = home.map(Path::to_path_buf).unwrap_or_else(|| {
        let h = std::env::temp_dir().join(format!("managr-check-home-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        h
    });
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(folder).env("HOME", &home).output().unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        home,
    }
}

/// `import … from "managr/ui"` resolves to the copy Managr puts beside the
/// mod. A folder outside your mods folder is checked from a scratch copy
/// and never written to.
#[test]
fn a_mod_importing_managr_ui_checks_without_writing_outside_your_mods() {
    let _ = std::fs::remove_dir_all(fixture("ui-import").join("managr"));
    let r = check("ui-import");
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(!fixture("ui-import").join("managr").exists(), "the fixture was written to");
}

/// One of yours gets this Managr's copy in place, as a load would give it.
#[test]
fn a_mod_of_yours_importing_managr_ui_gets_this_managrs_copy() {
    let home = std::env::temp_dir().join(format!("managr-check-home-ui-yours-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let mine = home.join(".config/managr/mods/ui-import");
    std::fs::create_dir_all(&mine).unwrap();
    for f in ["main.js", "mod.json"] {
        std::fs::copy(fixture("ui-import").join(f), mine.join(f)).unwrap();
    }
    // A stale copy is rewritten.
    std::fs::create_dir_all(mine.join("managr")).unwrap();
    std::fs::write(mine.join("managr/ui.js"), "export const old = 1;").unwrap();
    let r = check_at(&mine, "ui-yours", Some(&home));
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    let copy = std::fs::read_to_string(mine.join("managr/ui.js")).unwrap();
    assert_eq!(copy, include_str!("../ui/ui.js"));
}

/// A linked mod folder in your mods folder isn't written through.
#[test]
fn a_linked_mod_importing_managr_ui_is_not_written_through() {
    let home = std::env::temp_dir().join(format!("managr-check-home-ui-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let mods = home.join(".config/managr/mods");
    std::fs::create_dir_all(&mods).unwrap();
    let elsewhere = home.join("elsewhere/ui-import");
    std::fs::create_dir_all(&elsewhere).unwrap();
    for f in ["main.js", "mod.json"] {
        std::fs::copy(fixture("ui-import").join(f), elsewhere.join(f)).unwrap();
    }
    std::os::unix::fs::symlink(&elsewhere, mods.join("ui-import")).unwrap();
    let r = check_at(&mods.join("ui-import"), "ui-link", Some(&home));
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(!elsewhere.join("managr").exists(), "written through the link");
}

/// `--wait` draws the mod again after its async reads, which a check
/// answers with samples.
#[test]
fn waiting_shows_what_async_reads_bring() {
    let home = std::env::temp_dir().join(format!("managr-check-home-waits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(fixture("waits")).args(["--wait", "500"]).env("HOME", &home).output().unwrap();
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stdout.contains("Sample holiday") && stdout.contains("after 500 ms"), "{stdout}");
    // Without it, one draw: the placeholder only, nothing printed.
    let r = check("waits");
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(!r.stdout.contains("Sample"), "{}", r.stdout);
    let wide = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(fixture("waits")).args(["--wait", "6000"]).env("HOME", &home).output().unwrap();
    assert_eq!(wide.status.code(), Some(2));
}

#[test]
fn a_syntax_error_fails_with_its_file_and_line() {
    let r = check("syntax-error");
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(r.stderr.contains("syntax-error/main.js") && r.stderr.contains(":5:"), "{}", r.stderr);
    assert!(r.stderr.contains("check failed"), "{}", r.stderr);
}

#[test]
fn a_capability_without_a_why_fails() {
    let r = check("missing-why");
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(r.stderr.contains("missing-why/mod.json: capability \"calendar\" needs a \"why\""), "{}", r.stderr);
}

#[test]
fn a_view_that_throws_fails_with_its_message() {
    let r = check("view-throws");
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(r.stderr.contains("the view broke on purpose") && r.stderr.contains("view-throws/main.js"), "{}", r.stderr);
}

#[test]
fn a_missing_folder_fails_and_a_bad_command_line_is_a_usage_error() {
    let r = check("no-such-mod");
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("no such folder"), "{}", r.stderr);
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).args(["check"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn the_skill_is_printed_as_compiled_in() {
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("--skill").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), include_str!("../src/SKILL.md"));
}

#[test]
fn a_new_mod_from_preferences_passes() {
    // The files Preferences › Mods › New Mod with AI… writes (new_mod.rs),
    // title filled in as it does.
    let root = std::env::temp_dir().join(format!("managr-check-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("mods/world-clock");
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in [("mod.json", include_str!("../scaffold/mod.json")), ("main.js", include_str!("../scaffold/main.js"))] {
        std::fs::write(dir.join(file), text.replace("{{title}}", "World clock")).unwrap();
    }
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    for place in ["tile", "rail", "popover"] {
        let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(&dir).args(["--place", place]).env("HOME", &home).output().unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(0), "{place}: {stdout}\n{stderr}");
        assert!(!stderr.contains("warning"), "{place}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shot_fails_plainly_without_managr() {
    let home = std::env::temp_dir().join(format!("managr-shot-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).args(["shot", "x.png"]).env("HOME", &home).current_dir(&home).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Managr isn't running"), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!home.join("x.png").exists());
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).args(["shot", "x.jpg"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&home);
}

/// Section 10 of the mod spec, the complete example, as files: the code
/// blocks under "`pomodoro/<file>`:".
fn spec_example(into: &Path) {
    let spec = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/README.md")).unwrap();
    let start = spec.find("## 10. A complete example").expect("section 10");
    let section = &spec[start..spec[start..].find("\n## 11.").map_or(spec.len(), |e| start + e)];
    std::fs::create_dir_all(into).unwrap();
    for file in ["mod.json", "clock.js", "main.js"] {
        let at = section.find(&format!("`pomodoro/{file}`:")).unwrap_or_else(|| panic!("no pomodoro/{file} in section 10"));
        let rest = &section[at..];
        let body = rest.split_once("```").and_then(|(_, b)| b.split_once('\n')).map(|(_, b)| b).unwrap();
        std::fs::write(into.join(file), &body[..body.find("```").unwrap()]).unwrap();
    }
}

#[test]
fn the_specs_complete_example_passes_in_every_place() {
    let dir = std::env::temp_dir().join(format!("managr-check-example-{}/pomodoro", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    spec_example(&dir);
    for place in ["rail", "popover", "tile"] {
        let home = std::env::temp_dir().join(format!("managr-check-home-example-{place}-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(&dir).args(["--place", place]).env("HOME", &home).output().unwrap();
        assert!(out.status.success(), "{place}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn the_shipped_themes_and_the_designs_check() {
    // Managr's own theme and the loud test theme, as shipped and as the
    // design package has them: managr check accepts each, with no warning.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["theme/managr.json", "theme/loud.json", "../docs/design/2026-12-23/managr.json", "../docs/design/2026-12-23/loud.json"] {
        let r = check_at(&root.join(file), &file.replace(['/', '.'], "-"), None);
        assert_eq!(r.code, 0, "{file}\nstdout: {}\nstderr: {}", r.stdout, r.stderr);
        assert!(r.stdout.contains("(a theme)"), "{file}: {}", r.stdout);
        // The design's managr.json is no longer byte for byte Managr's own
        // (that has setup's `mods` block, decision 0040), so it's checked
        // as a file of yours that takes Managr's name: that warning only.
        let stderr: Vec<&str> = r.stderr.lines().filter(|l| !(file.starts_with("../docs") && l.contains("a theme of yours called managr isn't used"))).collect();
        assert!(!stderr.iter().any(|l| l.contains("warning")), "{file}: {}", r.stderr);
    }
}

/// The managr/ui gallery (every component, every state it can be drawn in
/// at rest) passes once its reads settle, under Managr's theme, under
/// `loud`, in either appearance, and draws a shot. A theme that isn't
/// there fails the check.
#[test]
fn the_ui_gallery_passes_under_each_theme_and_draws_a_shot() {
    let home = std::env::temp_dir().join(format!("managr-check-home-gallery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let run = |extra: &[&str]| Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(fixture("ui-gallery")).args(["--wait", "500"]).args(extra).env("HOME", &home).output().unwrap();
    for extra in [&[][..], &["--theme", "loud"], &["--theme", "managr", "--appearance", "light"], &["--theme", "loud", "--appearance", "light"]] {
        let out = run(extra);
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(0), "{extra:?}\nstdout: {stdout}\nstderr: {stderr}");
        assert!(stdout.contains("Nothing wants you"), "{extra:?}: {stdout}");
        assert!(!stderr.contains("warning"), "{extra:?}: {stderr}");
    }
    // Under loud, the components draw loud's tokens: its font and accent.
    let loud = String::from_utf8_lossy(&run(&["--theme", "loud"]).stdout).into_owned();
    assert!(loud.contains("Comic Sans MS") && loud.contains("#00ff00"), "{loud}");
    let shot = home.join("gallery.png");
    let out = run(&["--shot", shot.to_str().unwrap(), "--size", "1200x900"]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read(&shot).unwrap().starts_with(b"\x89PNG"));
    // A file by its path, even one named like a built-in.
    let file = home.join("managr.json");
    std::fs::write(&file, r##"{ "semantic": { "accent": "#123456" } }"##).unwrap();
    let by_path = run(&["--theme", file.to_str().unwrap()]);
    assert_eq!(by_path.status.code(), Some(0), "{}", String::from_utf8_lossy(&by_path.stderr));
    assert!(String::from_utf8_lossy(&by_path.stdout).contains("#123456"));
    let missing = run(&["--theme", "no-such-theme"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no-such-theme"));
}

/// A theme's `mods` block reaches only the mod it names (decision 0039):
/// under a theme with overrides for wifi, wifi's shot changes and music's
/// doesn't. Checking the theme warns about a mod that isn't there.
#[test]
fn a_scoped_override_changes_only_its_mods_shot() {
    let home = std::env::temp_dir().join(format!("managr-check-home-scoped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let theme = home.join("scoped.json");
    std::fs::write(
        &theme,
        r##"{ "mods": {
            "wifi": { "component": { "row": { "height": 40 } }, "semantic": { "fg": "#ff3399", "accent": "{teal.600}" } },
            "not-installed": { "semantic": { "fg": "#000" } }
        } }"##,
    )
    .unwrap();
    let checked = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(&theme).env("HOME", &home).output().unwrap();
    assert_eq!(checked.status.code(), Some(0), "{}", String::from_utf8_lossy(&checked.stderr));
    assert!(String::from_utf8_lossy(&checked.stderr).contains("warning: mods.not-installed:"), "{}", String::from_utf8_lossy(&checked.stderr));
    let mods = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
    let shot = |name: &str, extra: &[&str], scoped: bool| {
        let file = home.join(format!("{name}-{scoped}.png"));
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_managr"));
        cmd.arg("check").arg(mods.join(name)).args(["--place", "popover", "--wait", "300"]).args(extra).arg("--shot").arg(&file).env("HOME", &home);
        if scoped {
            cmd.arg("--theme").arg(&theme);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{name} {scoped}: {}", String::from_utf8_lossy(&out.stderr));
        std::fs::read(&file).unwrap()
    };
    assert_ne!(shot("wifi", &[], false), shot("wifi", &[], true), "wifi's overrides didn't reach it");
    let music = ["--props", r#"{"name": "Music"}"#];
    assert_eq!(shot("music", &music, false), shot("music", &music, true), "wifi's overrides reached music");
}

/// A fresh home for a test: empty, made again each run.
fn fresh_home(tag: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("managr-check-home-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

fn run_check(folder: &Path, home: &Path, extra: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_managr")).arg("check").arg(folder).args(extra).env("HOME", home).output().unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        home: home.to_path_buf(),
    }
}

/// A host's embedded built-ins are drawn in a check (the popover's card
/// for Music, the rail's sections and items), with the check's samples
/// and defaults: a mod switched off in settings.json is still drawn, and
/// nothing is written into the home folder, settings.json included.
#[test]
fn a_hosts_embedded_built_ins_are_drawn_and_nothing_is_written() {
    let home = fresh_home("embeds-builtin");
    let settings = home.join(".config/managr/settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let text = r#"{ "music": { "enabled": false }, "popover": { "routes": [{ "match": ["*"], "mod": "window" }] } }"#;
    std::fs::write(&settings, text).unwrap();
    let mods = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
    let shots = std::env::temp_dir().join(format!("managr-check-embeds-shots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&shots);
    std::fs::create_dir_all(&shots).unwrap();
    let shot = shots.join("popover.png");
    let r = run_check(&mods.join("popover"), &home, &["--props", r#"{"name": "Music"}"#, "--wait", "300", "--shot", shot.to_str().unwrap(), "--size", "320x300"]);
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(r.stdout.contains("embedded music (content):") && r.stdout.contains("Nothing playing"), "{}", r.stdout);
    assert!(std::fs::read(&shot).unwrap().starts_with(b"\x89PNG"));
    let r = run_check(&mods.join("rail"), &home, &["--wait", "300"]);
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    for embedded in ["embedded apps (s0-running):", "embedded trash (item-trash):", "embedded preferences (item-preferences):"] {
        assert!(r.stdout.contains(embedded), "{embedded}: {}", r.stdout);
    }
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), text);
    assert_eq!(files_under(&home), vec![settings]);
    let _ = std::fs::remove_dir_all(&shots);
}

/// A check of one of yours embeds your mods (and gets `checking()`); a
/// check of a folder elsewhere embeds built-ins only.
#[test]
fn a_check_of_one_of_yours_embeds_yours_and_elsewhere_only_built_ins() {
    let home = fresh_home("embeds-yours");
    let mods = home.join(".config/managr/mods");
    for name in ["embeds", "embed-child"] {
        std::fs::create_dir_all(mods.join(name)).unwrap();
        for f in ["main.js", "mod.json"] {
            std::fs::copy(fixture(name).join(f), mods.join(name).join(f)).unwrap();
        }
    }
    let r = run_check(&mods.join("embeds"), &home, &["--wait", "100"]);
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(r.stdout.contains("embedded embed-child (child):") && r.stdout.contains("Child in popover, checking true"), "{}", r.stdout);
    let elsewhere = run_check(&fixture("embeds"), &home, &["--wait", "100"]);
    assert_eq!(elsewhere.code, 1, "stdout: {}\nstderr: {}", elsewhere.stdout, elsewhere.stderr);
    assert!(elsewhere.stderr.contains("embedded mod embed-child (child): no mod called embed-child to embed"), "{}", elsewhere.stderr);
}

/// An embedded mod that never finishes loading fails the check, as the
/// checked one would: herdr's runtime interrupts it, well inside the 20
/// seconds a check may take.
#[test]
fn an_embedded_mod_that_loops_fails_the_check() {
    let home = fresh_home("embeds-loops");
    let mods = home.join(".config/managr/mods");
    for name in ["embeds", "embed-loops"] {
        std::fs::create_dir_all(mods.join(name)).unwrap();
        for f in ["main.js", "mod.json"] {
            std::fs::copy(fixture(name).join(f), mods.join(name).join(f)).unwrap();
        }
    }
    let start = std::time::Instant::now();
    let r = run_check(&mods.join("embeds"), &home, &["--props", r#"{"child": "embed-loops"}"#, "--wait", "100"]);
    assert_eq!(r.code, 1, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(r.stderr.contains("embedded mod embed-loops (child): interrupted"), "{}", r.stderr);
    assert!(start.elapsed() < std::time::Duration::from_secs(20));
}
