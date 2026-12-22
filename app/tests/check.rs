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
