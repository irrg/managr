//! What Managr writes into your folder (`~/.config/managr`, crate::paths),
//! for you and for an agent writing mods there: `<name>.error` in `mods/`
//! beside a mod of yours that failed to load or whose view threw, and on
//! every start, at the top of your folder (beside settings.json and
//! `mods/`), the mod guide (`AGENTS.md`: `mods/README.md`, then
//! `mods/guide/from-herdr.md`), a `CLAUDE.md` pointing at it, and the type
//! files for editors.
//!
//! Every write stays inside the folder: file names are plain (no `/`, never
//! `.` or `..`), a file is written beside its final name and renamed into
//! place (a link already there is replaced, never followed), and the
//! temporary file is made fresh with `O_NOFOLLOW`. A linked `mods/` isn't
//! written to at all (paths::real_dir); a linked `~/.config/managr` is
//! resolved first, so writes land in the real folder.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use super::*;

/// The first line of every `CLAUDE.md` Managr writes: one starting with it
/// is Managr's to rewrite; any other is yours and never touched.
pub const CLAUDE_MARK: &str = "<!-- Written by Managr. Delete this line to keep your own version: Managr then leaves the file alone. -->";

/// What `CLAUDE.md` says, under the mark.
const CLAUDE_BODY: &str = "Read AGENTS.md (and AGENTS.local.md if present).\n";

/// Above the guide in `AGENTS.md`.
const AGENTS_HEADER: &str = "<!-- Written by Managr on every start, from the mod spec in Managr.app: edits here are lost.\n     Your own notes for agents belong in AGENTS.local.md, which Managr never touches. -->\n\n";

/// Writes `text` to `dir/file` whole, or not at all, without following a
/// link at either name.
pub fn write_in(dir: &Path, file: &str, text: &str) -> Result<(), String> {
    plain_name(file)?;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = dir.join(format!(".{file}.{}.{n}.managr", std::process::id()));
    let target = dir.join(file);
    let written = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(&temp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        // rename(2) replaces a link at the target, not what it points to.
        std::fs::rename(&temp, &target)
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("cannot write {}: {e}", target.display())
    })
}

/// `managr/ui`: optional building blocks for mods, drawn from theme()
/// tokens (MAN-27; early: the set and its API wait on the design work).
pub const UI_JS: &str = include_str!("../../ui/ui.js");

/// The folder, beside a mod's files, that holds Managr's copy. herdr's
/// runtime can't serve JavaScript a host provides, but a bare specifier
/// that's neither a built-in nor a HostModule resolves to the mod's own
/// files: `managr/ui` is `<mod>/managr/ui.js`. So Managr puts a copy there.
/// The watcher (watch.rs) doesn't look in it.
pub const UI_FOLDER: &str = "managr";

/// Whether any of a mod's own `.js`/`.mjs` files (outside `managr/`,
/// hidden entries, links and `node_modules`, eight folders deep, as the
/// watcher looks) imports
/// `managr/ui`.
pub fn imports_ui(dir: &Path) -> bool {
    let mut pending = vec![(dir.to_path_buf(), 0usize)];
    let mut seen = 0usize;
    while let Some((d, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let skip = name == "node_modules" || (depth == 0 && name == UI_FOLDER);
                if depth < 8 && !skip {
                    pending.push((entry.path(), depth + 1));
                }
                continue;
            }
            let source = name.rsplit_once('.').is_some_and(|(_, e)| e == "js" || e == "mjs");
            if !kind.is_file() || !source {
                continue;
            }
            seen += 1;
            if seen > 512 {
                return false;
            }
            if std::fs::read_to_string(entry.path()).is_ok_and(|s| s.contains("\"managr/ui\"") || s.contains("'managr/ui'")) {
                return true;
            }
        }
    }
    false
}

/// Puts this Managr's `managr/ui.js` in a mod's folder when the mod imports
/// `managr/ui`, rewriting a copy that differs (so a mod always runs against
/// the Managr it runs in). True when it wrote. Nothing is written through a
/// link: a linked mod folder or `managr/` is refused, and the file is
/// written as write_in writes. Callers choose the folder: one of yours
/// (place_ui_if_yours), the bundle's at build time (write_editor_files) or
/// a check's scratch copy.
pub fn place_ui(dir: &Path) -> Result<bool, String> {
    if !imports_ui(dir) {
        return Ok(false);
    }
    crate::paths::real_dir(dir)?;
    let folder = dir.join(UI_FOLDER);
    crate::paths::real_dir(&folder)?;
    let file = folder.join("ui.js");
    let same = std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) && std::fs::read_to_string(&file).is_ok_and(|s| s == UI_JS);
    if same {
        return Ok(false);
    }
    write_in(&folder, "ui.js", UI_JS)?;
    Ok(true)
}

/// Whether `dir` is a mod folder directly in your mods folder (a real one,
/// not a link to elsewhere, in a mods folder that isn't a link either).
pub fn in_your_mods(dir: &Path) -> bool {
    let mods = user_dir();
    let real = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    if !real(&mods) || !real(dir) {
        return false;
    }
    let (Ok(mods), Some(parent)) = (std::fs::canonicalize(&mods), dir.parent()) else { return false };
    std::fs::canonicalize(parent).is_ok_and(|p| p == mods)
}

/// place_ui, for a mod in your mods folder only; anywhere else, nothing.
pub fn place_ui_if_yours(dir: &Path) -> Result<bool, String> {
    if !in_your_mods(dir) {
        return Ok(false);
    }
    place_ui(dir)
}

/// place_ui, for a built-in mod in the repo's `mods/` (a build run from
/// the repo, whose built-ins are the repo's own files): the bundle's
/// built-ins have the copy from bundle.sh, and nothing is written inside
/// an app. Anywhere else, nothing.
pub fn place_ui_if_repo_builtin(dir: &Path) -> Result<bool, String> {
    let (Ok(builtins), Some(parent)) = (std::fs::canonicalize(builtin_dir()), dir.parent()) else { return Ok(false) };
    let in_app = builtins.ancestors().any(|a| a.extension().is_some_and(|e| e == "app"));
    if in_app || std::fs::canonicalize(parent).ok().as_deref() != Some(builtins.as_path()) {
        return Ok(false);
    }
    place_ui(dir)
}

/// Removes `dir/file` if it's there (a link is removed, not followed).
pub(super) fn remove_in(dir: &Path, file: &str) -> Result<(), String> {
    plain_name(file)?;
    let target = dir.join(file);
    match std::fs::symlink_metadata(&target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(m) if m.is_dir() => Err(format!("{} is a folder", target.display())),
        _ => std::fs::remove_file(&target).map_err(|e| format!("cannot remove {}: {e}", target.display())),
    }
}

/// The `.error` file's name for a mod.
fn error_file(name: &str) -> Result<String, String> {
    plain_name(name)?;
    Ok(format!("{name}.error"))
}

/// The `.error` files of one mods folder: written when a mod of yours fails,
/// removed when it loads and draws cleanly. Each loaded copy (by key)
/// reports what happened to it; the file says the last failure, and goes
/// once a copy loads or draws cleanly after it.
pub struct ErrorFiles {
    dir: PathBuf,
    /// What each mod's file says now, as far as this run knows (None: no
    /// file). Absent: not looked at yet this run (a file from an earlier run
    /// may be there).
    written: HashMap<String, Option<String>>,
}

impl ErrorFiles {
    pub fn new(dir: PathBuf) -> Self {
        ErrorFiles { dir, written: HashMap::new() }
    }

    /// Says what happened when mod `name` loaded or drew: `Some(why)` it
    /// failed, `None` it went cleanly. Writes or removes its file when that
    /// changes what it should say.
    pub fn report(&mut self, name: &str, error: Option<&str>) -> Result<(), String> {
        let file = error_file(name)?;
        let want = error.map(|e| format!("{}\n", e.trim_end()));
        if self.written.get(name) == Some(&want) {
            return Ok(());
        }
        // Never through a linked mods folder.
        crate::paths::real_dir(&self.dir)?;
        match &want {
            Some(text) => write_in(&self.dir, &file, text)?,
            None => remove_in(&self.dir, &file)?,
        }
        self.written.insert(name.to_string(), want);
        Ok(())
    }
}

thread_local! {
    static ERRORS: std::cell::RefCell<Option<ErrorFiles>> = const { std::cell::RefCell::new(None) };
}

/// Reports a load or render outcome for a mod, writing its `.error` only
/// for a mod of yours (never Preferences, never a built-in's folder).
pub fn report_error(name: &str, error: Option<&str>) {
    if name == PREFERENCES || !is_yours(name) {
        return;
    }
    ERRORS.with_borrow_mut(|e| {
        let files = e.get_or_insert_with(|| ErrorFiles::new(user_dir()));
        if let Err(why) = files.report(name, error) {
            eprintln!("managr: {why}");
        }
    });
}

/// What a check, or a person, needs beside their mods: the guide, a
/// `CLAUDE.md` pointing at it, and the type files.
pub struct Guide<'a> {
    /// The mod spec (`mods/README.md`).
    pub spec: &'a str,
    /// The parts of herdr's guide true for Managr, under Managr's notes
    /// (`mods/guide/from-herdr.md`, from scripts/sync-herdr-guide).
    pub herdr: &'a str,
    /// herdr's element types (`gpui-kit.d.ts`), for the pinned runtime.
    pub elements: &'a str,
    /// The `managr` module's types.
    pub managr: &'a str,
}

/// Writes the guide into `dir` (your folder), creating it if needed (never
/// through a link at it): `AGENTS.md` always, the type files always,
/// `CLAUDE.md` only when there's none or it's Managr's own.
/// `AGENTS.local.md` is never touched.
pub fn write_guide(dir: &Path, guide: &Guide) -> Result<(), String> {
    crate::paths::real_dir(dir)?;
    let herdr = if guide.herdr.is_empty() { String::new() } else { format!("\n{}", guide.herdr) };
    write_in(dir, "gpui-kit.d.ts", guide.elements)?;
    write_in(dir, "managr.d.ts", guide.managr)?;
    if claude_md_is_managrs(&dir.join("CLAUDE.md")) {
        write_in(dir, "CLAUDE.md", &format!("{CLAUDE_MARK}\n{CLAUDE_BODY}"))?;
    }
    // ~/.config/managr may be versioned, with an AGENTS.md of the person's.
    if !is_managrs(&dir.join("AGENTS.md"), AGENTS_HEADER.lines().next().unwrap_or_default()) {
        return Err(format!("{} isn't Managr's: the mod guide wasn't written (move yours to AGENTS.local.md)", dir.join("AGENTS.md").display()));
    }
    write_in(dir, "AGENTS.md", &format!("{AGENTS_HEADER}{}{herdr}", guide.spec))
}

/// Whether Managr may write `CLAUDE.md` here: there's none, or it's a plain
/// file Managr wrote (its mark on the first line). A link is never Managr's.
fn claude_md_is_managrs(path: &Path) -> bool {
    is_managrs(path, CLAUDE_MARK)
}

/// Whether Managr may write the file at `path`: there's none, or it's a
/// plain file whose first line is `mark`. A link is never Managr's.
fn is_managrs(path: &Path, mark: &str) -> bool {
    match std::fs::symlink_metadata(path) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(m) if !m.file_type().is_file() => false,
        Ok(_) => std::fs::read_to_string(path).is_ok_and(|t| t.lines().next() == Some(mark)),
    }
}

/// The guide as this Managr has it: the bundled spec and herdr's parts, the
/// element types for its runtime and its own module's.
pub fn write_guide_now() {
    let readme = builtin_dir().join("README.md");
    let spec = match std::fs::read_to_string(&readme) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("managr: no mod guide to write ({}: {e})", readme.display());
            return;
        }
    };
    let from_herdr = builtin_dir().join("guide/from-herdr.md");
    let herdr = std::fs::read_to_string(&from_herdr).unwrap_or_else(|e| {
        eprintln!("managr: the mod guide goes without herdr's parts ({}: {e})", from_herdr.display());
        String::new()
    });
    let elements = herdr_shell::type_declarations(&crate::embed::components());
    let guide = Guide { spec: &spec, herdr: &herdr, elements: &elements, managr: DECLARATIONS };
    if let Err(e) = write_guide(&crate::paths::config(), &guide) {
        eprintln!("managr: {e}");
    }
    // Your mods folder beside it, so there's a place to put them.
    if let Err(e) = crate::paths::real_dir(&user_dir()) {
        eprintln!("managr: {e}");
    }
}

/// Writes, into every mod in `mods` (a folder with a `main.js`), the editor
/// files herdr's runtime writes beside a mod when it loads it
/// (`gpui-kit.d.ts`: this Managr's elements and the modules the mod's policy
/// gives it, so Preferences' differs; `jsconfig.json`), through the very
/// function the runtime calls, and returns what it wrote. The runtime leaves
/// a `gpui-kit.d.ts` alone when it already says the same and a
/// `jsconfig.json` alone once there is one, so after this a load writes
/// nothing: `bundle.sh` runs it (`managr --bundle-types`) on the built-in
/// mods before signing, and the signed bundle stays sealed when they load.
pub fn write_editor_files(mods: &Path) -> Result<Vec<PathBuf>, String> {
    let components = crate::embed::components();
    let mut written = Vec::new();
    let entries = std::fs::read_dir(mods).map_err(|e| format!("cannot read {}: {e}", mods.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|d| d.join("main.js").is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Before signing, like the type files, so a load writes nothing.
        if place_ui(&dir)? {
            written.push(dir.join("managr/ui.js"));
        }
        // The runtime reads the modules from the policy the mod loads with.
        herdr_shell::policy::set_default(editor_policy(&name).map_err(|e| format!("{name}: {e}"))?);
        let made = herdr_shell::write_type_declarations_with_components(&dir, &components).map_err(|e| format!("cannot write editor files in {}: {e}", dir.display()))?;
        written.extend(made);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("managr-folder-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn guide() -> Guide<'static> {
        Guide { spec: "# Writing a Managr mod\n", herdr: "# From herdr's guide\n", elements: "// elements\n", managr: "declare module \"managr\" {}\n" }
    }

    #[test]
    fn error_files_are_written_then_cleared() {
        let d = temp("errors");
        let mut e = ErrorFiles::new(d.clone());
        let file = d.join("clock.error");
        e.report("clock", Some("main.js:3: SyntaxError: unexpected token")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "main.js:3: SyntaxError: unexpected token\n");
        e.report("clock", Some("render threw")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "render threw\n");
        e.report("clock", None).unwrap();
        assert!(!file.exists());
        // Nothing left behind.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn a_stale_error_from_an_earlier_run_goes_on_a_clean_load() {
        let d = temp("stale");
        std::fs::write(d.join("clock.error"), "old\n").unwrap();
        ErrorFiles::new(d.clone()).report("clock", None).unwrap();
        assert!(!d.join("clock.error").exists());
    }

    #[test]
    fn error_files_refuse_odd_names_and_never_follow_links() {
        let d = temp("odd");
        let mut e = ErrorFiles::new(d.join("mods"));
        std::fs::create_dir_all(d.join("mods")).unwrap();
        for bad in ["", ".", "..", "../x", "a/b"] {
            assert!(e.report(bad, Some("x")).is_err(), "{bad:?}");
        }
        // A link where the error goes: replaced, its target untouched.
        let outside = d.join("outside.txt");
        std::fs::write(&outside, "keep").unwrap();
        std::os::unix::fs::symlink(&outside, d.join("mods/clock.error")).unwrap();
        e.report("clock", Some("boom")).unwrap();
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
        assert!(!std::fs::symlink_metadata(d.join("mods/clock.error")).unwrap().file_type().is_symlink());
        // Removing a link removes the link only.
        std::fs::remove_file(d.join("mods/clock.error")).unwrap();
        std::os::unix::fs::symlink(&outside, d.join("mods/clock.error")).unwrap();
        e.report("clock", None).unwrap();
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
        assert!(std::fs::symlink_metadata(d.join("mods/clock.error")).is_err());
    }

    #[test]
    fn nothing_is_written_through_a_linked_mods_folder() {
        let d = temp("linked-mods");
        std::fs::create_dir_all(d.join("real")).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("mods")).unwrap();
        assert!(ErrorFiles::new(d.join("mods")).report("clock", Some("boom")).unwrap_err().contains("link"));
        assert!(write_guide(&d.join("mods"), &guide()).is_err());
        assert_eq!(std::fs::read_dir(d.join("real")).unwrap().count(), 0);
    }

    #[test]
    fn the_guide_is_written_and_the_folder_made() {
        let d = temp("guide").join("mods");
        write_guide(&d, &guide()).unwrap();
        let agents = std::fs::read_to_string(d.join("AGENTS.md")).unwrap();
        assert!(agents.contains("rewritten") || agents.contains("on every start"));
        assert!(agents.contains("AGENTS.local.md"));
        assert!(agents.ends_with("# Writing a Managr mod\n\n# From herdr's guide\n"));
        assert_eq!(std::fs::read_to_string(d.join("gpui-kit.d.ts")).unwrap(), "// elements\n");
        assert!(d.join("managr.d.ts").is_file());
        let claude = std::fs::read_to_string(d.join("CLAUDE.md")).unwrap();
        assert!(claude.starts_with(CLAUDE_MARK) && claude.contains("Read AGENTS.md (and AGENTS.local.md if present)."));
        // Written again on the next start: still Managr's, so rewritten.
        write_guide(&d, &guide()).unwrap();
        assert!(std::fs::read_to_string(d.join("CLAUDE.md")).unwrap().starts_with(CLAUDE_MARK));
    }

    #[test]
    fn the_guide_is_the_spec_then_herdrs_parts() {
        let d = temp("parts");
        // As shipped: the repo's spec and herdr's parts, in that order.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
        let spec = std::fs::read_to_string(root.join("README.md")).unwrap();
        let herdr = std::fs::read_to_string(root.join("guide/from-herdr.md")).unwrap();
        write_guide(&d, &Guide { spec: &spec, herdr: &herdr, elements: "", managr: "" }).unwrap();
        let agents = std::fs::read_to_string(d.join("AGENTS.md")).unwrap();
        let (at_spec, at_herdr) = (agents.find("# Writing a Managr mod").unwrap(), agents.find("# From herdr's guide").unwrap());
        assert!(at_spec < at_herdr);
        assert!(agents.ends_with(&herdr));
        // Without herdr's parts, just the spec.
        write_guide(&d, &Guide { spec: &spec, herdr: "", elements: "", managr: "" }).unwrap();
        assert!(std::fs::read_to_string(d.join("AGENTS.md")).unwrap().ends_with(&spec));
    }

    #[test]
    fn your_claude_md_and_agents_local_md_are_never_touched() {
        let d = temp("yours");
        std::fs::write(d.join("CLAUDE.md"), "my own notes\n").unwrap();
        std::fs::write(d.join("AGENTS.local.md"), "mine\n").unwrap();
        write_guide(&d, &guide()).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("CLAUDE.md")).unwrap(), "my own notes\n");
        assert_eq!(std::fs::read_to_string(d.join("AGENTS.local.md")).unwrap(), "mine\n");
        // The mark anywhere but the first line doesn't make it Managr's.
        std::fs::write(d.join("CLAUDE.md"), format!("mine\n{CLAUDE_MARK}\n")).unwrap();
        write_guide(&d, &guide()).unwrap();
        assert!(std::fs::read_to_string(d.join("CLAUDE.md")).unwrap().starts_with("mine\n"));
    }

    #[test]
    fn linked_or_unmarked_guide_files_are_left_alone() {
        let d = temp("links");
        let mods = d.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let outside = d.join("elsewhere.md");
        std::fs::write(&outside, format!("{CLAUDE_MARK}\nkeep\n")).unwrap();
        std::os::unix::fs::symlink(&outside, mods.join("CLAUDE.md")).unwrap();
        std::os::unix::fs::symlink(&outside, mods.join("AGENTS.md")).unwrap();
        assert!(write_guide(&mods, &guide()).unwrap_err().contains("isn't Managr's"));
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), format!("{CLAUDE_MARK}\nkeep\n"));
        assert!(std::fs::symlink_metadata(mods.join("CLAUDE.md")).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(mods.join("AGENTS.md")).unwrap().file_type().is_symlink());
        // Your own AGENTS.md (in a versioned ~/.config/managr): kept.
        std::fs::remove_file(mods.join("AGENTS.md")).unwrap();
        std::fs::write(mods.join("AGENTS.md"), "# my agents file\n").unwrap();
        assert!(write_guide(&mods, &guide()).is_err());
        assert_eq!(std::fs::read_to_string(mods.join("AGENTS.md")).unwrap(), "# my agents file\n");
    }

    #[test]
    fn after_the_editor_files_are_written_loading_a_built_in_writes_nothing() {
        // Every built-in mod, copied as bundle.sh copies them.
        let d = temp("editor-files");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
        for e in std::fs::read_dir(&root).unwrap().flatten() {
            if e.path().join("main.js").is_file() {
                let to = d.join(e.file_name());
                crate::mods::copy_dir(&e.path(), &to).unwrap();
                let _ = std::fs::remove_file(to.join("gpui-kit.d.ts"));
                let _ = std::fs::remove_file(to.join("jsconfig.json"));
            }
        }
        let first = write_editor_files(&d).unwrap();
        assert!(first.iter().any(|p| p.ends_with("rail/gpui-kit.d.ts")), "{first:?}");
        assert!(first.iter().any(|p| p.ends_with("rail/jsconfig.json")), "{first:?}");
        // What herdr's runtime does on each load, with the elements Managr
        // gives it (mods/mod.rs, Mods::new): nothing left to write.
        // The policy decides the modules: Preferences' has its own functions.
        let components = crate::embed::components();
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            herdr_shell::policy::set_default(editor_policy(&name).unwrap());
            let again = herdr_shell::write_type_declarations_with_components(&e.path(), &components).unwrap();
            assert!(again.is_empty(), "loading {} would write {again:?}", e.path().display());
            let types = std::fs::read_to_string(e.path().join("gpui-kit.d.ts")).unwrap();
            assert!(types.contains("declare module \"managr\"") && types.contains("export function checking()"), "{name}");
            assert_eq!(types.contains("export function setModEnabled"), name == PREFERENCES, "{name}");
        }
        assert!(write_editor_files(&d).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
