//! What Preferences puts outside Managr's own folders, each only when you
//! click its button (never at launch, never quietly):
//!
//! - the `managr` Agent Skill for Claude Code, at
//!   `~/.claude/skills/managr/SKILL.md`;
//! - the `managr` command on your PATH: `~/.local/bin/managr`, a link to
//!   Managr's program (no /usr/local/bin, no admin password).
//!
//! Neither replaces anything that isn't Managr's unless told to (`replace`,
//! once Preferences has asked you), and some things never: a folder, a file
//! of yours where the command goes, a link in place of the skill's folder.
//! Writes never follow a link at the final name: the skill is written
//! beside its place and renamed in (mods::write_in), the command's link is
//! made fresh and renamed over the old link.

use std::path::{Path, PathBuf};

/// The skill as this Managr ships it (also in Managr.app's Resources).
pub const SKILL: &str = include_str!("../skill/SKILL.md");

/// The start of the line that marks a SKILL.md as Managr's, followed by
/// its version: `<!-- managr-skill 1: …`.
const SKILL_MARK: &str = "<!-- managr-skill ";

/// The person's home folder.
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// `path` with the home folder written as `~`, for showing.
pub fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if !home.as_os_str().is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

/// The version in a SKILL.md's mark, when it has one (near the top, after
/// the frontmatter): Managr's copy. None: someone else's.
fn mark_version(text: &str) -> Option<u32> {
    text.lines().take(12).find_map(|l| l.strip_prefix(SKILL_MARK)).and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
}

/// The version of the skill this Managr ships.
pub fn bundled_version() -> u32 {
    mark_version(SKILL).unwrap_or(0)
}

/// Where the skill is, as far as installing it goes.
#[derive(Debug, PartialEq)]
pub enum Skill {
    Missing,
    /// Managr's, the same as this Managr ships.
    Current,
    /// Managr's, older than this Managr's (or changed): Update.
    Outdated,
    /// Put there by a newer Managr: left as it is.
    Newer,
    /// A SKILL.md (or a link) that isn't Managr's: replaced only if you say so.
    Foreign,
    /// Something Managr won't write over or through, and why.
    Blocked(String),
}

impl Skill {
    pub fn key(&self) -> &'static str {
        match self {
            Skill::Missing => "missing",
            Skill::Current => "current",
            Skill::Outdated => "outdated",
            Skill::Newer => "newer",
            Skill::Foreign => "foreign",
            Skill::Blocked(_) => "blocked",
        }
    }
}

/// The skill's folder: `~/.claude/skills/managr`.
pub fn skill_dir(home: &Path) -> PathBuf {
    home.join(".claude/skills/managr")
}

pub fn skill_status(home: &Path) -> Skill {
    let dir = skill_dir(home);
    match std::fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Skill::Missing,
        Err(e) => return Skill::Blocked(format!("can't look at {}: {e}", tilde(&dir, home))),
        Ok(m) if m.file_type().is_symlink() => return Skill::Blocked(format!("{} is a link; Managr won't write through it", tilde(&dir, home))),
        Ok(m) if !m.is_dir() => return Skill::Blocked(format!("{} isn't a folder", tilde(&dir, home))),
        Ok(_) => {}
    }
    let file = dir.join("SKILL.md");
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Skill::Missing,
        Err(e) => Skill::Blocked(format!("can't look at {}: {e}", tilde(&file, home))),
        Ok(m) if m.file_type().is_symlink() => Skill::Foreign,
        Ok(m) if !m.is_file() => Skill::Blocked(format!("{} isn't a file", tilde(&file, home))),
        Ok(_) => match std::fs::read_to_string(&file) {
            Ok(text) if text == SKILL => Skill::Current,
            Ok(text) => match mark_version(&text) {
                None => Skill::Foreign,
                Some(v) if v > bundled_version() => Skill::Newer,
                Some(_) => Skill::Outdated,
            },
            // Not text: not Managr's.
            Err(_) => Skill::Foreign,
        },
    }
}

/// Installs or updates the skill. `replace`: you said to replace a
/// SKILL.md that isn't Managr's (or a newer Managr's).
pub fn install_skill(home: &Path, replace: bool) -> Result<(), String> {
    let dir = skill_dir(home);
    let shown = tilde(&dir.join("SKILL.md"), home);
    match skill_status(home) {
        Skill::Current => return Ok(()),
        Skill::Blocked(why) => return Err(why),
        Skill::Foreign if !replace => return Err(format!("{shown} isn't Managr's: say so to replace it")),
        Skill::Newer if !replace => return Err(format!("{shown} came from a newer Managr")),
        _ => {}
    }
    make_dirs(&dir)?;
    // Made just now, or there before: still a folder, not a link.
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        _ => return Err(format!("{} isn't a folder", tilde(&dir, home))),
    }
    crate::mods::write_in(&dir, "SKILL.md", SKILL)
}

fn make_dirs(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o755).create(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))
}

/// Where the `managr` command goes: `~/.local/bin/managr`.
pub fn link_path(home: &Path) -> PathBuf {
    home.join(".local/bin/managr")
}

/// Managr's program, for the command's link to point at: the one in the
/// Managr.app this runs from (for a tile, the one it was made from).
pub fn program() -> Result<PathBuf, String> {
    let bundle = crate::pin::app_bundle().ok_or("Managr isn't running from an app")?;
    program_in(&bundle)
}

/// Where Managr runs from, as far as the command's link goes: a link to a
/// copy that goes away (a disk image, macOS's temporary copy of a download)
/// or that's still marked as downloaded breaks, so it's refused with what
/// to do. Only read: Managr never moves itself, and never touches the
/// quarantine mark or Gatekeeper.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Placement {
    /// Fine for the link.
    Installed,
    /// On a read-only disk under /Volumes: its disk image.
    DiskImage,
    /// A download on another disk under /Volumes, which can be ejected.
    OtherDisk,
    /// Run by macOS from a temporary copy (App Translocation), because it
    /// was opened where it was downloaded.
    Translocated,
    /// Outside Applications and still marked as downloaded (quarantined).
    Quarantined,
}

impl Placement {
    /// For Preferences: None when it's fine.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Placement::Installed => None,
            Placement::DiskImage => Some("diskImage"),
            Placement::OtherDisk => Some("otherDisk"),
            Placement::Translocated => Some("translocated"),
            Placement::Quarantined => Some("quarantined"),
        }
    }

    /// What's wrong and what to do, when something is.
    pub fn problem(self) -> Option<String> {
        const DO: &str = "Move Managr to Applications, then open it from there.";
        let what = match self {
            Placement::Installed => return None,
            Placement::DiskImage => "Managr is running from its disk image, which goes away when it's ejected.",
            Placement::OtherDisk => "Managr is running from a downloaded copy on another disk, which can be ejected.",
            Placement::Translocated => "macOS is running a temporary copy of Managr, because it was opened where it was downloaded.",
            Placement::Quarantined => "This copy of Managr is still marked as downloaded, and it isn't in Applications.",
        };
        Some(format!("{what} {DO}"))
    }
}

/// Where `bundle` is, from its path and what's read about it: whether its
/// disk is read-only and whether it carries the quarantine mark.
fn placement_of(bundle: &Path, home: &Path, read_only: bool, quarantined: bool) -> Placement {
    if bundle.components().any(|c| c.as_os_str() == "AppTranslocation") {
        return Placement::Translocated;
    }
    // A writable disk of your own (a build there, say) is fine unless the
    // copy is a download, which can be ejected with it.
    if bundle.starts_with("/Volumes") && (read_only || quarantined) {
        return if read_only { Placement::DiskImage } else { Placement::OtherDisk };
    }
    let in_applications = bundle.starts_with("/Applications") || (!home.as_os_str().is_empty() && bundle.starts_with(home.join("Applications")));
    if quarantined && !in_applications {
        return Placement::Quarantined;
    }
    Placement::Installed
}

/// Where Managr's app `bundle` is (reads its disk's flags and its
/// quarantine mark; changes nothing).
pub fn placement(bundle: &Path) -> Placement {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(bundle.as_os_str().as_bytes()) else { return placement_of(bundle, &home(), false, false) };
    // SAFETY: statfs fills `fs`; c is a valid C string.
    let mut fs: libc::statfs = unsafe { std::mem::zeroed() };
    let read_only = unsafe { libc::statfs(c.as_ptr(), &raw mut fs) } == 0 && (fs.f_flags & libc::MNT_RDONLY as u32) != 0;
    // SAFETY: a size query (no buffer) of one attribute, not following a link.
    let quarantined = unsafe { libc::getxattr(c.as_ptr(), c"com.apple.quarantine".as_ptr(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW) } >= 0;
    // The bundle's path is a real one (pin::app_bundle): so is home's here.
    let home = home();
    placement_of(bundle, &std::fs::canonicalize(&home).unwrap_or(home), read_only, quarantined)
}

fn program_in(bundle: &Path) -> Result<PathBuf, String> {
    // A disk image, a copy macOS moved aside, a download: it'll be gone, or
    // macOS stops it.
    if let Some(why) = placement(bundle).problem() {
        return Err(why);
    }
    let program = bundle.join("Contents/MacOS/managr");
    if !program.is_file() {
        return Err(format!("{} has no program in it", bundle.display()));
    }
    Ok(program)
}

/// What's where the command goes.
#[derive(Debug, PartialEq)]
pub enum Link {
    Missing,
    /// A link to this Managr's program.
    Current,
    /// A link Managr made to another copy of its program (a tile's or a
    /// helper's in Application Support, or another Managr.app): Managr's
    /// own, so it's updated without asking.
    Stale(PathBuf),
    /// A link to something else: replaced only if you say so.
    Elsewhere(PathBuf),
    /// A file or folder of yours: never replaced.
    Yours,
}

impl Link {
    pub fn key(&self) -> &'static str {
        match self {
            Link::Missing => "missing",
            Link::Current => "current",
            Link::Stale(_) => "stale",
            Link::Elsewhere(_) => "elsewhere",
            Link::Yours => "file",
        }
    }
}

pub fn link_status(home: &Path, program: &Path) -> Link {
    let link = link_path(home);
    match std::fs::symlink_metadata(&link) {
        Err(_) => Link::Missing,
        Ok(m) if m.file_type().is_symlink() => match std::fs::read_link(&link) {
            Ok(target) if target == program => Link::Current,
            Ok(target) if is_managrs(&target, &crate::paths::support_in(home)) => Link::Stale(target),
            Ok(target) => Link::Elsewhere(target),
            Err(_) => Link::Yours,
        },
        Ok(_) => Link::Yours,
    }
}

/// Whether a link's target is a copy of Managr's program: inside
/// Application Support/Managr (a tile's or a helper's app), or the program
/// of an app called Managr.app.
fn is_managrs(target: &Path, support: &Path) -> bool {
    let program = target.ends_with("Contents/MacOS/managr");
    program && (target.starts_with(support) || target.components().any(|c| c.as_os_str() == "Managr.app"))
}

/// Whether Managr's Agent Skill or its `managr` command is installed (by
/// any Managr): the opt-in to the AI loop, which turns `managr shot` on
/// (shot.rs). Says which, for the log.
pub fn agent_loop_installed(home: &Path) -> Option<&'static str> {
    if matches!(skill_status(home), Skill::Current | Skill::Outdated | Skill::Newer) {
        return Some("the Agent Skill is installed");
    }
    let link = link_path(home);
    let managrs = std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink())
        && std::fs::read_link(&link).is_ok_and(|target| is_managrs(&target, &crate::paths::support_in(home)) && target.is_file());
    managrs.then_some("the managr command is installed")
}

/// Makes `~/.local/bin/managr` a link to `program`, making the folder if
/// needed. `replace`: you said to replace a link that points elsewhere.
pub fn install_link(home: &Path, program: &Path, replace: bool) -> Result<(), String> {
    let link = link_path(home);
    let shown = tilde(&link, home);
    let bin = link.parent().ok_or("no folder for the link")?.to_path_buf();
    match link_status(home, program) {
        Link::Current => Ok(()),
        Link::Yours => Err(format!("{shown} is a file of yours, so Managr leaves it alone: rename or remove it, then try again")),
        Link::Elsewhere(to) if !replace => Err(format!("{shown} links to {}: say so to replace it", to.display())),
        Link::Missing => {
            make_dirs(&bin)?;
            // Fails if anything has appeared there since.
            std::os::unix::fs::symlink(program, &link).map_err(|e| format!("cannot make {shown}: {e}"))
        }
        Link::Elsewhere(_) | Link::Stale(_) => {
            // A fresh link beside it, renamed over the old link (rename(2)
            // replaces the link, never what it points to).
            let temp = bin.join(format!(".managr.{}.link", std::process::id()));
            let _ = std::fs::remove_file(&temp);
            std::os::unix::fs::symlink(program, &temp).map_err(|e| format!("cannot make {shown}: {e}"))?;
            // Still a link (not swapped for a file meanwhile)?
            let still = std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink());
            let done = if still { std::fs::rename(&temp, &link).map_err(|e| format!("cannot replace {shown}: {e}")) } else { Err(format!("{shown} changed; try again")) };
            if done.is_err() {
                let _ = std::fs::remove_file(&temp);
            }
            done
        }
    }
}

/// Whether a PATH holds `~/.local/bin` (as itself, `~/…` or `$HOME/…`).
pub fn on_path(path: &str, home: &Path) -> bool {
    let want = home.join(".local/bin");
    path.split(':').any(|entry| {
        let entry = entry.trim_end_matches('/');
        let expanded = if let Some(rest) = entry.strip_prefix("~/") {
            home.join(rest)
        } else if let Some(rest) = entry.strip_prefix("$HOME/").or_else(|| entry.strip_prefix("${HOME}/")) {
            home.join(rest)
        } else {
            PathBuf::from(entry)
        };
        expanded == want
    })
}

/// Your shell's PATH, as a new terminal gets it: your login shell, run
/// interactively (it reads your ~/.zshrc). None if it can't be told within a
/// few seconds. Slow: call off the UI thread.
pub fn shell_path() -> Option<String> {
    use std::io::Read;
    const MARK: &str = "__MANAGR_PATH__";
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
    let mut child = std::process::Command::new(&shell)
        .args(["-l", "-i", "-c", &format!("printf '\\n{MARK}%s\\n' \"$PATH\"")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < std::time::Duration::from_secs(4) => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    out.lines().rev().find_map(|l| l.strip_prefix(MARK)).map(str::to_owned)
}

/// The file to add `~/.local/bin` to PATH in, and the line, for your shell.
pub fn path_line(shell: &str) -> (&'static str, &'static str) {
    match Path::new(shell).file_name().and_then(|n| n.to_str()) {
        Some("bash") => ("~/.bash_profile", "export PATH=\"$HOME/.local/bin:$PATH\""),
        Some("fish") => ("~/.config/fish/config.fish", "fish_add_path ~/.local/bin"),
        _ => ("~/.zshrc", "export PATH=\"$HOME/.local/bin:$PATH\""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temp_home(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("managr-install-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn skill_file(home: &Path) -> PathBuf {
        skill_dir(home).join("SKILL.md")
    }

    #[test]
    fn the_bundled_skill_is_marked_and_in_the_agent_skills_format() {
        assert!(SKILL.starts_with("---\nname: managr\ndescription: "));
        assert!(bundled_version() >= 1);
        assert!(SKILL.contains("managr --skill") && SKILL.contains("AGENTS.md"));
    }

    #[test]
    fn the_skill_installs_then_reads_as_current() {
        let home = temp_home("skill");
        assert_eq!(skill_status(&home), Skill::Missing);
        install_skill(&home, false).unwrap();
        assert_eq!(std::fs::read_to_string(skill_file(&home)).unwrap(), SKILL);
        assert_eq!(skill_status(&home), Skill::Current);
        // Nothing else left in the folder.
        assert_eq!(std::fs::read_dir(skill_dir(&home)).unwrap().count(), 1);
        install_skill(&home, false).unwrap();
    }

    #[test]
    fn an_older_managr_skill_is_updated_without_asking() {
        let home = temp_home("older");
        std::fs::create_dir_all(skill_dir(&home)).unwrap();
        std::fs::write(skill_file(&home), "---\nname: managr\ndescription: x\n---\n<!-- managr-skill 0: old -->\nold\n").unwrap();
        assert_eq!(skill_status(&home), Skill::Outdated);
        install_skill(&home, false).unwrap();
        assert_eq!(skill_status(&home), Skill::Current);
        // From a newer Managr: left alone unless you say so.
        let newer = format!("---\nname: managr\n---\n<!-- managr-skill {}: -->\n", bundled_version() + 1);
        std::fs::write(skill_file(&home), &newer).unwrap();
        assert_eq!(skill_status(&home), Skill::Newer);
        assert!(install_skill(&home, false).is_err());
        assert_eq!(std::fs::read_to_string(skill_file(&home)).unwrap(), newer);
    }

    #[test]
    fn a_skill_that_isnt_managrs_is_never_replaced_without_asking() {
        let home = temp_home("foreign");
        std::fs::create_dir_all(skill_dir(&home)).unwrap();
        std::fs::write(skill_file(&home), "---\nname: managr\n---\nmy own\n").unwrap();
        assert_eq!(skill_status(&home), Skill::Foreign);
        assert!(install_skill(&home, false).is_err());
        assert_eq!(std::fs::read_to_string(skill_file(&home)).unwrap(), "---\nname: managr\n---\nmy own\n");
        // The mark further down than the top doesn't make it Managr's.
        let late = format!("{}\n<!-- managr-skill 1: -->\n", "line\n".repeat(20));
        std::fs::write(skill_file(&home), &late).unwrap();
        assert_eq!(skill_status(&home), Skill::Foreign);
        // Told to: replaced.
        install_skill(&home, true).unwrap();
        assert_eq!(skill_status(&home), Skill::Current);
    }

    #[test]
    fn the_skill_never_writes_through_links() {
        let home = temp_home("links");
        let outside = home.join("outside.md");
        std::fs::write(&outside, "keep").unwrap();
        // SKILL.md a link: someone else's; replaced (the link, not its
        // target) only when told to.
        std::fs::create_dir_all(skill_dir(&home)).unwrap();
        symlink(&outside, skill_file(&home)).unwrap();
        assert_eq!(skill_status(&home), Skill::Foreign);
        assert!(install_skill(&home, false).is_err());
        install_skill(&home, true).unwrap();
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
        assert!(std::fs::symlink_metadata(skill_file(&home)).unwrap().is_file());
        // The skill's folder a link: never written through, even when told to.
        std::fs::remove_dir_all(skill_dir(&home)).unwrap();
        let elsewhere = home.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        symlink(&elsewhere, skill_dir(&home)).unwrap();
        assert!(matches!(skill_status(&home), Skill::Blocked(_)));
        assert!(install_skill(&home, true).is_err());
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
        // SKILL.md a folder: blocked.
        std::fs::remove_file(skill_dir(&home)).unwrap();
        std::fs::create_dir_all(skill_file(&home)).unwrap();
        assert!(matches!(skill_status(&home), Skill::Blocked(_)));
        assert!(install_skill(&home, true).is_err());
    }

    fn fake_app(home: &Path) -> PathBuf {
        let program = home.join("Applications/Managr.app/Contents/MacOS/managr");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "program").unwrap();
        program
    }

    #[test]
    fn the_command_link_is_made_with_its_folder() {
        let home = temp_home("link");
        let program = fake_app(&home);
        assert_eq!(link_status(&home, &program), Link::Missing);
        install_link(&home, &program, false).unwrap();
        assert_eq!(std::fs::read_link(link_path(&home)).unwrap(), program);
        assert_eq!(link_status(&home, &program), Link::Current);
        install_link(&home, &program, false).unwrap();
        assert_eq!(std::fs::read_dir(home.join(".local/bin")).unwrap().count(), 1);
    }

    #[test]
    fn the_command_link_never_replaces_yours_without_asking() {
        let home = temp_home("link-yours");
        let program = fake_app(&home);
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        // A file of yours: never replaced, even when told to.
        std::fs::write(link_path(&home), "my script").unwrap();
        assert_eq!(link_status(&home, &program), Link::Yours);
        assert!(install_link(&home, &program, false).is_err());
        assert!(install_link(&home, &program, true).is_err());
        assert_eq!(std::fs::read_to_string(link_path(&home)).unwrap(), "my script");
        // A folder: the same.
        std::fs::remove_file(link_path(&home)).unwrap();
        std::fs::create_dir(link_path(&home)).unwrap();
        assert!(install_link(&home, &program, true).is_err());
        std::fs::remove_dir(link_path(&home)).unwrap();
        // A link elsewhere: asked first; then the link is replaced, its
        // target untouched.
        let other = home.join("other-managr");
        std::fs::write(&other, "other").unwrap();
        symlink(&other, link_path(&home)).unwrap();
        assert_eq!(link_status(&home, &program), Link::Elsewhere(other.clone()));
        assert!(install_link(&home, &program, false).is_err());
        assert_eq!(std::fs::read_link(link_path(&home)).unwrap(), other);
        install_link(&home, &program, true).unwrap();
        assert_eq!(std::fs::read_link(link_path(&home)).unwrap(), program);
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "other");
        assert_eq!(std::fs::read_dir(home.join(".local/bin")).unwrap().count(), 1);
        // A link Managr made to a tile's copy of its program: Managr's own,
        // updated without asking.
        let tile = crate::paths::support_in(&home).join("Tiles/managr-preferences.app/Contents/MacOS/managr");
        std::fs::remove_file(link_path(&home)).unwrap();
        symlink(&tile, link_path(&home)).unwrap();
        assert_eq!(link_status(&home, &program), Link::Stale(tile.clone()));
        install_link(&home, &program, false).unwrap();
        assert_eq!(std::fs::read_link(link_path(&home)).unwrap(), program);
        // Another Managr.app's program: the same.
        std::fs::remove_file(link_path(&home)).unwrap();
        let other_app = PathBuf::from("/Volumes/Old/Managr.app/Contents/MacOS/managr");
        symlink(&other_app, link_path(&home)).unwrap();
        assert_eq!(link_status(&home, &program), Link::Stale(other_app));
    }

    #[test]
    fn the_program_must_be_a_real_installed_app() {
        let home = temp_home("program");
        let program = fake_app(&home);
        assert_eq!(program_in(&home.join("Applications/Managr.app")).unwrap(), program);
        assert!(program_in(Path::new("/Volumes/Managr/Managr.app")).is_err());
        assert!(program_in(Path::new("/private/var/folders/x/AppTranslocation/y/d/Managr.app")).is_err());
        assert!(program_in(&home.join("Nowhere.app")).is_err());
    }

    #[test]
    fn the_skill_or_the_command_counts_as_the_ai_loop_installed() {
        let home = temp_home("loop");
        assert_eq!(agent_loop_installed(&home), None);
        // A SKILL.md that isn't Managr's: not Managr's opt-in.
        std::fs::create_dir_all(skill_dir(&home)).unwrap();
        std::fs::write(skill_file(&home), "---\nname: managr\n---\nmy own\n").unwrap();
        assert_eq!(agent_loop_installed(&home), None);
        install_skill(&home, true).unwrap();
        assert!(agent_loop_installed(&home).is_some_and(|w| w.contains("Skill")));
        std::fs::remove_dir_all(home.join(".claude")).unwrap();
        // A link to something else, or a file of yours: no.
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        symlink(home.join("other"), link_path(&home)).unwrap();
        assert_eq!(agent_loop_installed(&home), None);
        std::fs::remove_file(link_path(&home)).unwrap();
        std::fs::write(link_path(&home), "#!/bin/sh").unwrap();
        assert_eq!(agent_loop_installed(&home), None);
        std::fs::remove_file(link_path(&home)).unwrap();
        // A link to a Managr that's gone: no.
        symlink(home.join("Gone/Managr.app/Contents/MacOS/managr"), link_path(&home)).unwrap();
        assert_eq!(agent_loop_installed(&home), None);
        std::fs::remove_file(link_path(&home)).unwrap();
        // A link to Managr's program, this copy or another.
        let program = fake_app(&home);
        install_link(&home, &program, false).unwrap();
        assert!(agent_loop_installed(&home).is_some_and(|w| w.contains("command")));
    }

    #[test]
    fn the_link_needs_managr_where_it_stays() {
        let home = Path::new("/Users/me");
        let at = |p: &str, ro: bool, q: bool| placement_of(Path::new(p), home, ro, q);
        assert_eq!(at("/Applications/Managr.app", false, false), Placement::Installed);
        // Quarantined in Applications: macOS has let it run; fine.
        assert_eq!(at("/Applications/Managr.app", false, true), Placement::Installed);
        assert_eq!(at("/Users/me/Applications/Managr.app", false, true), Placement::Installed);
        assert_eq!(at("/Volumes/Managr/Managr.app", true, true), Placement::DiskImage);
        assert_eq!(at("/Volumes/External/Apps/Managr.app", false, true), Placement::OtherDisk);
        // A build of yours on another disk: fine.
        assert_eq!(at("/Volumes/Dev/managr/app/target/Managr.app", false, false), Placement::Installed);
        assert_eq!(at("/private/var/folders/ab/T/AppTranslocation/1234/d/Managr.app", true, true), Placement::Translocated);
        assert_eq!(at("/Users/me/Downloads/Managr.app", false, true), Placement::Quarantined);
        // Outside Applications, not quarantined (a build of your own): fine.
        assert_eq!(at("/Users/me/src/managr/app/target/Managr.app", false, false), Placement::Installed);
        // Someone else's Applications isn't yours.
        assert_eq!(at("/Users/other/Applications/Managr.app", false, true), Placement::Quarantined);
        for p in [Placement::DiskImage, Placement::OtherDisk, Placement::Translocated, Placement::Quarantined] {
            assert!(p.problem().unwrap().ends_with("Move Managr to Applications, then open it from there."), "{p:?}");
            assert!(p.key().is_some());
        }
        assert_eq!(Placement::Installed.problem(), None);
        assert_eq!(Placement::Installed.key(), None);
    }

    #[test]
    fn a_quarantined_copy_is_read_from_its_mark() {
        let home = temp_home("quarantine");
        let app = home.join("Downloads/Managr.app");
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(placement(&app), Placement::Installed);
        let set = std::process::Command::new("xattr").args(["-w", "com.apple.quarantine", "0081;00000000;Test;"]).arg(&app).status().unwrap();
        assert!(set.success());
        assert_eq!(placement(&app), Placement::Quarantined);
        assert!(program_in(&app).unwrap_err().contains("still marked as downloaded"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn path_holds_local_bin_however_written() {
        let home = Path::new("/Users/me");
        assert!(on_path("/usr/bin:/Users/me/.local/bin", home));
        assert!(on_path("/Users/me/.local/bin/:/bin", home));
        assert!(on_path("~/.local/bin", home));
        assert!(on_path("$HOME/.local/bin", home));
        assert!(!on_path("/usr/bin:/Users/me/bin:/Users/other/.local/bin", home));
        assert!(!on_path("", home));
        assert_eq!(path_line("/bin/zsh").0, "~/.zshrc");
        assert_eq!(path_line("/opt/homebrew/bin/fish").1, "fish_add_path ~/.local/bin");
        assert_eq!(tilde(&home.join(".local/bin/managr"), home), "~/.local/bin/managr");
    }
}
