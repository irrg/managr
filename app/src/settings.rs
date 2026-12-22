//! Your settings, in `~/.config/managr/settings.json`: one block per mod,
//! holding only what you changed from its defaults. Each mod declares its
//! settings, with defaults, under `"settings"` in its `mod.json` (mod spec
//! 0.2); the rail's own settings are the `rail` mod's.
//!
//! ```json
//! { "rail": { "side": "right", "margin": 5 }, "calendar": { "refresh": 60 } }
//! ```
//!
//! What Managr only tracks for itself (app order, the Dock's saved settings) stays in
//! state.json.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use serde_json::{Map, Value};

pub fn path() -> PathBuf {
    #[cfg(test)]
    if let Some(p) = TEST_PATH.with_borrow(|p| p.clone()) {
        return p;
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/managr/settings.json")
}

#[cfg(test)]
thread_local! {
    /// A scratch settings file for this test thread.
    static TEST_PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Points settings at a scratch folder for this test (thread), its
/// settings.json holding `text`. state.json and the old files migrations
/// read sit beside it there, so a test never touches the real ones. For
/// tests anywhere in the app.
#[cfg(test)]
pub(crate) fn scratch(tag: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("managr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.json");
    TEST_PATH.with_borrow_mut(|p| *p = Some(file.clone()));
    std::fs::write(&file, text).unwrap();
    file
}

/// The scratch folder this test thread uses, if any.
#[cfg(test)]
pub(crate) fn scratch_dir() -> Option<PathBuf> {
    TEST_PATH.with_borrow(|p| p.as_ref().and_then(|f| f.parent().map(|d| d.to_path_buf())))
}

thread_local! {
    /// The file as last read, and its modification time then.
    static CACHE: RefCell<Option<(Option<SystemTime>, Map<String, Value>)>> = const { RefCell::new(None) };
    /// What's wrong with the file as last read, if anything.
    static PROBLEM: RefCell<Option<String>> = const { RefCell::new(None) };
    /// What the log last said the rail won't use.
    static SAID: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

/// The whole file, read again only when it changed on disk.
fn all() -> Map<String, Value> {
    let stamp = modified();
    CACHE.with_borrow_mut(|cache| {
        if let Some((at, map)) = cache.as_ref()
            && *at == stamp
        {
            return map.clone();
        }
        // Unreadable or broken: read as empty (defaults everywhere), and
        // said so (Preferences shows it). Writes never start from this:
        // they parse the file themselves and refuse a broken one.
        let (map, problem) = match std::fs::read_to_string(path()) {
            Ok(text) => match parse(&text) {
                Ok(map) => (map, None),
                Err(e) => (Map::new(), Some(format!("settings.json can't be read: {e}"))),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Map::new(), None),
            Err(e) => (Map::new(), Some(format!("settings.json can't be read: {e}"))),
        };
        if let Some(p) = &problem {
            eprintln!("managr: {p}");
        }
        // What the rail won't use as written, said once per change.
        // (Not again for the same words: a size dragged writes often.)
        let said = map.get("rail").and_then(|r| r.as_object()).and_then(|r| block_problem("rail", r));
        SAID.with_borrow_mut(|last| {
            if let Some(p) = &said
                && last.as_ref() != Some(p)
            {
                eprintln!("managr: settings.json: rail: {p}");
            }
            *last = said;
        });
        PROBLEM.with_borrow_mut(|slot| *slot = problem);
        *cache = Some((stamp, map.clone()));
        map
    })
}

/// What's wrong with settings.json, if it can't be read (its values then
/// count as unset).
pub fn problem() -> Option<String> {
    all();
    PROBLEM.with_borrow(|p| p.clone())
}

/// When settings.json last changed (to notice edits made elsewhere).
pub fn stamp() -> Option<SystemTime> {
    modified()
}

/// JSON with comments (`//`, `/* */`) and trailing commas, as plain JSON:
/// each comment and stray comma blanked out with spaces (newlines kept), so
/// an error's line and column still point into the original.
pub fn strip_jsonc(text: &str) -> String {
    let mut out: Vec<char> = strip_comments(text).chars().collect();
    // Trailing commas: a comma followed (past blanks) by } or ].
    let mut i = 0;
    let mut in_string = false;
    while i < out.len() {
        let c = out[i];
        if in_string {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
        } else if c == ',' {
            let next = out[i + 1..].iter().find(|c| !c.is_whitespace());
            // Only after a value: `{,}` or `"a": ,` stay errors.
            let prev = out[..i].iter().rev().find(|c| !c.is_whitespace());
            let after_value = !matches!(prev, Some('{') | Some('[') | Some(',') | Some(':') | None);
            if after_value && matches!(next, Some('}') | Some(']') | None) {
                out[i] = ' ';
            }
        }
        i += 1;
    }
    out.into_iter().collect()
}

/// JSON with comments, each comment blanked out with spaces (newlines
/// kept); commas, trailing or not, stay.
pub fn strip_comments(text: &str) -> String {
    let b: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = b.clone();
    let mut i = 0;
    let mut in_string = false;
    while i < b.len() {
        let c = b[i];
        if in_string {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match (c, b.get(i + 1)) {
            ('"', _) => in_string = true,
            ('/', Some('/')) => {
                while i < b.len() && b[i] != '\n' {
                    out[i] = ' ';
                    i += 1;
                }
                continue;
            }
            ('/', Some('*')) => {
                while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/')) {
                    if b[i] != '\n' {
                        out[i] = ' ';
                    }
                    i += 1;
                }
                for k in i..(i + 2).min(b.len()) {
                    out[k] = ' ';
                }
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.into_iter().collect()
}

/// The file's text (comments allowed), as an object; an error in words when
/// it isn't one.
pub fn parse(text: &str) -> Result<Map<String, Value>, String> {
    let text = &strip_jsonc(text);
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("This has to be one object: { … }".into()),
        Err(e) => Err(format!("Line {}, column {}: {}", e.line(), e.column(), plain(&e))),
    }
}

fn plain(e: &serde_json::Error) -> String {
    let s = e.to_string();
    // serde's message ends with its own "at line … column …".
    s.split(" at line ").next().unwrap_or(&s).to_string()
}

/// A setting you've set for a mod, if any.
pub fn get(name: &str, key: &str) -> Option<Value> {
    all().get(name)?.get(key).cloned().filter(|v| !v.is_null())
}

/// Sets (or, with null, clears) one of a mod's settings and saves the
/// file. The file is edited through its syntax tree, so your comments and
/// layout stay; bundle ids get their app's name as a comment.
pub fn set(name: &str, key: &str, value: Value) {
    if let Err(e) = try_set(name, key, value) {
        eprintln!("managr: cannot save {name}.{key} in settings.json: {e}");
    }
}

/// As `set`, saying whether it worked (for moves that must not lose the
/// original when the save didn't happen).
pub fn try_set(name: &str, key: &str, value: Value) -> Result<(), String> {
    locked(|| set_locked(name, key, value))
}

fn set_locked(name: &str, key: &str, value: Value) -> Result<(), String> {
    if !value.is_null() {
        return put_raw(name, Some(key), &layout(&value, 1, true));
    }
    let text = edit_file(|root| {
        if let Some(block) = root.object_value(name)
            && let Some(prop) = block.get(key)
        {
            // Its description goes with it (Preferences writes it again,
            // with the setting commented out, while it's unset).
            for node in description_above(&prop) {
                node.remove();
            }
            prop.remove();
            // Its last setting gone, and no comments of yours in it: the
            // block goes too.
            let rest = block.to_string();
            if block.properties().is_empty() && !rest.contains("//") && !rest.contains("/*")
                && let Some(prop) = root.get(name)
            {
                prop.remove();
            }
        }
    })?;
    parse(&text)?;
    save_file(&text)
}

/// The comment lines right above a setting, back to a blank line or
/// anything else (`{`, the setting before): its description. With the
/// newlines that end them.
fn description_above(prop: &jsonc_parser::cst::CstObjectProp) -> Vec<jsonc_parser::cst::CstNode> {
    let mut remove = Vec::new();
    let mut back = prop.previous_siblings();
    // Past its own indentation to the end of the line above.
    let mut newline = loop {
        match back.next() {
            Some(n) if n.is_whitespace() => continue,
            Some(n) if n.is_newline() => break n,
            _ => return remove,
        }
    };
    loop {
        let mut line = Vec::new();
        let mut above = None;
        for n in back.by_ref() {
            if n.is_newline() {
                above = Some(n);
                break;
            }
            line.push(n);
        }
        // Only a line that's one comment and its indentation.
        let comments = line.iter().filter(|n| n.is_comment()).count();
        if comments != 1 || line.iter().any(|n| !n.is_comment() && !n.is_whitespace()) {
            break;
        }
        remove.push(newline);
        remove.extend(line);
        match above {
            Some(n) => newline = n,
            None => break,
        }
    }
    remove
}

/// The file through its syntax tree: `edit` changes the top-level object,
/// everything it doesn't touch (comments, spacing, order) prints back as it
/// was. The new text, not yet saved.
fn edit_file(edit: impl FnOnce(&CstObject)) -> Result<String, String> {
    // Only a missing file starts empty: any other failure to read must not
    // turn into writing a near-empty file over it.
    let text = match std::fs::read_to_string(path()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let text = if text.trim().is_empty() { "{\n}\n".to_string() } else { text };
    let root = CstRootNode::parse(&text, &ParseOptions::default()).map_err(|e| e.to_string())?;
    edit(&root.object_value_or_set());
    Ok(root.to_string())
}

/// Writes the file whole or not at all: to a temporary file beside it,
/// then renamed over it, so a crash mid-write can't leave half a file.
fn save_file(text: &str) -> Result<(), String> {
    write_atomic(&path(), text)
}

/// Runs one read-change-write of settings.json while holding a lock that
/// every Managr process (Managr, Preferences, tiles) takes for it, so two
/// writes happen one after the other, each on the other's result. A lock
/// that can't be taken (an unwritable folder) doesn't stop the write.
fn locked<T>(write: impl FnOnce() -> T) -> T {
    unsafe extern "C" {
        fn flock(fd: i32, op: i32) -> i32;
    }
    const EXCLUSIVE: i32 = 2;
    use std::os::fd::AsRawFd;
    let lock = path().with_extension("json.lock");
    if let Some(dir) = lock.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock);
    if let Ok(f) = &file {
        unsafe { flock(f.as_raw_fd(), EXCLUSIVE) };
    }
    // Released when `file` closes.
    write()
}

/// Writes any file the same way: whole, or not at all. Each write has a
/// temporary file of its own: shared, two writers could each rename the
/// other's half-written one into place.
pub(crate) fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.{}.{n}.saving", std::process::id()));
    std::fs::write(&temp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        e.to_string()
    })
}

/// A stand-in value, swapped for the real text once the tree has put it in
/// place: the tree can't hold comments a value brings with it.
/// It's made unique per write, so it can't match anything already in the
/// file.
fn mark() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("__managr_value_{}_{now}__", std::process::id())
}

/// Puts `raw` (JSON text, comments allowed) as the value of `name`, or of
/// `key` inside it, leaving the rest of the file as it is. Refuses (and
/// saves nothing) if the result wouldn't read back.
fn put_raw(name: &str, key: Option<&str>, raw: &str) -> Result<(), String> {
    let mark = mark();
    let text = edit_file(|root| {
        let place = |holder: &CstObject, prop: &str| match holder.get(prop) {
            Some(p) => p.set_value(CstInputValue::String(mark.clone())),
            None => {
                holder.append(prop, CstInputValue::String(mark.clone()));
            }
        };
        match key {
            None => place(root, name),
            Some(key) => place(&root.object_value_or_set(name), key),
        }
    })?;
    let quoted = format!("\"{mark}\"");
    let at = text.find(&quoted).ok_or("the value had nowhere to go")?;
    // Lines after the first take the indentation of the line it lands on,
    // and the file's own line endings.
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = text[line_start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let raw = without_trailing_comment(raw.trim());
    let raw = raw
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let l = l.trim_end_matches('\r');
            if i == 0 || l.is_empty() { l.to_string() } else { format!("{indent}{l}") }
        })
        .collect::<Vec<_>>()
        .join(newline);
    let text = format!("{}{}{}", &text[..at], raw, &text[at + quoted.len()..]);
    parse(&text)?;
    save_file(&text)
}

/// A value's text without a comment after its last line (`{ … } // note`):
/// the comma that follows a value in the file would land inside it.
fn without_trailing_comment(raw: &str) -> String {
    let plain: Vec<char> = strip_jsonc(raw).chars().collect();
    let end = plain.iter().rposition(|c| !c.is_whitespace()).map_or(0, |i| i + 1);
    raw.chars().take(end).collect()
}

/// One mod's block, as you set it.
pub fn get_block(name: &str) -> Map<String, Value> {
    all().get(name).and_then(|v| v.as_object()).cloned().unwrap_or_default()
}

/// One mod's block as it's written in the file, comments and all, its
/// indentation taken back to the left edge. None when there isn't one.
pub fn block_text(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(path()).ok()?;
    let root = CstRootNode::parse(&text, &ParseOptions::default()).ok()?;
    let value = root.object_value()?.get(name)?.value()?.to_string();
    let lines: Vec<&str> = value.lines().collect();
    let depth = lines.last().map_or(0, |l| l.len() - l.trim_start().len());
    let out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                return l.to_string();
            }
            let lead = l.len() - l.trim_start().len();
            l[lead.min(depth)..].to_string()
        })
        .collect();
    Some(out.join("\n"))
}

/// Saves one mod's block from edited text, comments and all: an object, or
/// empty to clear it. The rest of the file stays as it is.
pub fn save_block(name: &str, text: &str) -> Result<(), String> {
    locked(|| save_block_locked(name, text))
}

fn save_block_locked(name: &str, text: &str) -> Result<(), String> {
    let block = parse(text)?;
    if block.is_empty() && !text.contains("//") && !text.contains("/*") {
        let text = edit_file(|root| {
            if let Some(prop) = root.get(name) {
                prop.remove();
            }
        })?;
        parse(&text)?;
        return save_file(&text);
    }
    put_raw(name, None, text)
}

/// The app's name for each bundle id in `text` (strings shaped like one),
/// for a comment beside them: "Music, Calendar".
pub fn app_names(text: &str) -> Option<String> {
    let mut names = Vec::new();
    for (i, part) in text.split('"').enumerate() {
        let looks = i % 2 == 1 && part.split('.').count() >= 3 && !part.contains(['*', ' ', '/']);
        if !looks {
            continue;
        }
        if let Some(app) = crate::pin::app_path(part).and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())) {
            if !names.contains(&app) {
                names.push(app);
            }
        }
    }
    (!names.is_empty()).then(|| names.join(", "))
}

/// JSON laid out for reading: short lists and small objects on one line
/// (`{ "match": ["com.apple.Music"], "mod": "music" }`), the rest one entry
/// per line, indented two spaces per `depth` (the depth of `v` itself; its
/// closing bracket sits at depth - 1). With `annotate`, a line holding bundle
/// ids ends with their apps' names as a comment; the value's own last line
/// never does, so a comma can follow it.
pub fn layout(v: &Value, depth: usize, annotate: bool) -> String {
    layout_at(v, depth, annotate, true)
}

fn layout_at(v: &Value, depth: usize, annotate: bool, top: bool) -> String {
    let one_line = |v: &Value| -> String {
        match v {
            Value::Array(a) => format!("[{}]", a.iter().map(|x| layout_at(x, 0, false, false)).collect::<Vec<_>>().join(", ")),
            Value::Object(o) if o.is_empty() => "{}".into(),
            Value::Object(o) => format!(
                "{{ {} }}",
                o.iter().map(|(k, x)| format!("{}: {}", Value::String(k.clone()), layout_at(x, 0, false, false))).collect::<Vec<_>>().join(", ")
            ),
            other => other.to_string(),
        }
    };
    let flat = one_line(v);
    let simple = |x: &Value| !matches!(x, Value::Array(_) | Value::Object(_)) || one_line(x).len() <= 40;
    let fits = flat.len() <= 72
        && match v {
            Value::Array(a) => a.iter().all(simple),
            Value::Object(o) => o.values().all(simple),
            _ => true,
        };
    // The value's own last line can't carry a comment (a comma may follow
    // it), so names at the top push it onto lines of their own.
    let names_here = annotate && top && matches!(v, Value::Array(_) | Value::Object(_)) && app_names(&flat).is_some();
    if (fits && !names_here) || depth == 0 || !matches!(v, Value::Array(_) | Value::Object(_)) {
        return flat;
    }
    let pad = "  ".repeat(depth);
    let close = "  ".repeat(depth.saturating_sub(1));
    let items: Vec<(Option<String>, &Value)> = match v {
        Value::Array(a) => a.iter().map(|x| (None, x)).collect(),
        Value::Object(o) => o.iter().map(|(k, x)| (Some(k.clone()), x)).collect(),
        _ => unreachable!(),
    };
    let n = items.len();
    let lines: Vec<String> = items
        .into_iter()
        .enumerate()
        .map(|(i, (key, x))| {
            let child = layout_at(x, depth + 1, annotate, false);
            let comma = if i + 1 < n { "," } else { "" };
            let note = if annotate && !child.contains('\n') { app_names(&child).map(|n| format!(" // {n}")).unwrap_or_default() } else { String::new() };
            let key = key.map(|k| format!("{}: ", Value::String(k))).unwrap_or_default();
            format!("{pad}{key}{child}{comma}{note}")
        })
        .collect();
    let (open, shut) = if matches!(v, Value::Array(_)) { ("[", "]") } else { ("{", "}") };
    format!("{open}\n{}\n{close}{shut}", lines.join("\n"))
}

/// What a mod won't use in its block as written, in words, or None. Only
/// the rail's `sections` is checked: entries that aren't a section form,
/// and every section with `"running": true` after the first (they show
/// their own apps only). As the rail's mod reads them (mods/rail/rail.js,
/// resolveSections).
pub fn block_problem(name: &str, block: &Map<String, Value>) -> Option<String> {
    if name != "rail" {
        return None;
    }
    let sections = match block.get("sections") {
        None | Some(Value::Null) => return None,
        Some(Value::Array(list)) => list,
        Some(_) => return Some("sections isn't a list: the default rail shows.".into()),
    };
    let mut problems = Vec::new();
    let mut running = false;
    for (i, entry) in sections.iter().enumerate() {
        let Some(o) = entry.as_object() else {
            problems.push(format!("section {} isn't {{ apps }}, {{ items }} or {{ mod }}: left out", i + 1));
            continue;
        };
        let wants_running = match o.get("mod") {
            Some(Value::String(m)) if m == "apps" => {
                o.get("running") == Some(&Value::Bool(true)) || o.get("props").and_then(|p| p.get("running")) == Some(&Value::Bool(true))
            }
            Some(Value::String(m)) if !m.is_empty() => false,
            Some(Value::String(_)) => {
                problems.push(format!("section {} isn't {{ apps }}, {{ items }} or {{ mod }}: left out", i + 1));
                continue;
            }
            // A `mod` that isn't a name counts as none, as the rail reads it.
            _ if o.contains_key("apps") || o.get("running") == Some(&Value::Bool(true)) => o.get("running") == Some(&Value::Bool(true)),
            _ if o.contains_key("items") => false,
            _ => {
                problems.push(format!("section {} isn't {{ apps }}, {{ items }} or {{ mod }}: left out", i + 1));
                continue;
            }
        };
        if wants_running {
            if running {
                problems.push(format!(
                    "section {}: only the first section with \"running\": true takes in running apps; this one shows its own apps only",
                    i + 1
                ));
            }
            running = true;
        }
    }
    (!problems.is_empty()).then(|| format!("{}.", problems.join("; ")))
}

/// A mod's settings with its defaults filled in: its `mod.json` schema's
/// defaults, then what you set.
pub fn values(name: &str, schema: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(fields) = schema.as_object() {
        for (key, field) in fields {
            if let Some(default) = field.get("default") {
                out.insert(key.clone(), default.clone());
            }
        }
    }
    if let Some(Value::Object(mine)) = all().get(name) {
        for (k, v) in mine {
            if !v.is_null() {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// The rail's settings lived in state.json before 0.2: moved here once
/// (a flag in state.json says it's done, so clearing the rail's block later
/// doesn't bring them back). And `anchor` is now `position`. Pinned apps
/// written before apps got their names as comments are written again, once,
/// to get them.
pub fn migrate() {
    if crate::state::get("named_apps").is_none() {
        if let Some(v) = get("windows", "pinned") {
            set("windows", "pinned", v);
        }
        crate::state::set("named_apps", Value::Bool(true));
    }
    if let Some(v) = get("rail", "anchor") {
        if get("rail", "position").is_none() {
            set("rail", "position", v);
        }
        set("rail", "anchor", Value::Null);
    }
    if crate::state::get("rail_moved").is_some() {
        return;
    }
    if all().contains_key("rail") {
        crate::state::set("rail_moved", Value::Bool(true));
        return;
    }
    let mut rail = Map::new();
    let moves = [
        ("rail_side", "side"),
        ("rail_anchor", "position"),
        ("rail_length", "length"),
        ("rail_margin", "margin"),
        ("rail_hidden", "hidden"),
        ("pinned_size", "pinned_size"),
        ("spaces_size", "spaces_size"),
    ];
    for (old, new) in moves {
        if let Some(v) = crate::state::get(old).filter(|v| !v.is_null()) {
            rail.insert(new.into(), v);
        }
    }
    if rail.is_empty() {
        rail.insert("side".into(), Value::from("right"));
    }
    let mut moved = true;
    for (k, v) in rail {
        moved &= try_set("rail", &k, v).is_ok();
    }
    if moved {
        crate::state::set("rail_moved", Value::Bool(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_objects_and_explains_errors() {
        assert!(parse("").unwrap().is_empty());
        assert_eq!(parse(r#"{"rail":{"margin":5}}"#).unwrap()["rail"]["margin"], 5);
        assert!(parse("[1]").unwrap_err().contains("one object"));
        let e = parse("{\n  \"rail\": {,}\n}").unwrap_err();
        assert!(e.starts_with("Line 2"), "{e}");
    }

    #[test]
    fn layout_keeps_short_things_on_one_line() {
        let v: Value = serde_json::from_str(r#"[{"match":["x.y.zz"],"mod":"music"},{"match":["*"],"mod":"window"}]"#).unwrap();
        assert_eq!(layout(&v, 1, false), "[\n  { \"match\": [\"x.y.zz\"], \"mod\": \"music\" },\n  { \"match\": [\"*\"], \"mod\": \"window\" }\n]");
    }

    #[test]
    fn stripping_keeps_strings_and_every_character_in_place() {
        // Same length in characters, newlines where they were: errors and
        // positions still point into the original.
        let text = "{ \"a\": \"x//y\", /* é\n */ \"b\": \"q\\\\\" // end\n}";
        let plain = strip_jsonc(text);
        assert_eq!(plain.chars().count(), text.chars().count());
        assert_eq!(plain.matches('\n').count(), text.matches('\n').count());
        assert!(plain.contains("\"x//y\""), "{plain}");
        // A string ending in an escaped backslash still ends there.
        assert!(plain.contains("\"q\\\\\""), "{plain}");
        assert!(!plain.contains("end") && !plain.contains('é'), "{plain}");
        let v: Value = serde_json::from_str(&plain).unwrap();
        assert_eq!(v["b"], "q\\");
    }

    #[test]
    fn an_unset_setting_takes_its_description_with_it() {
        let file = scratch(
            "unset-described",
            "{\n  \"rail\": {\n    // Which edge.\n    \"side\": \"right\",\n\n    // Icon size, in 4 pt steps;\n    // drag to change it.\n    \"icon_size\": 44,\n\n    // Yours, about margins.\n\n    // Where it sits.\n    \"position\": \"center\"\n  }\n}\n",
        );
        set("rail", "icon_size", Value::Null);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("icon_size") && !text.contains("Icon size") && !text.contains("drag to"), "{text}");
        // Other comments stay: the one above the setting before, and a
        // note of yours set apart by a blank line.
        assert!(text.contains("// Which edge.") && text.contains("// Yours, about margins.") && text.contains("// Where it sits."), "{text}");
        // The first setting's description, right after the brace, goes too.
        set("rail", "side", Value::Null);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("Which edge") && text.contains("// Where it sits."), "{text}");
        assert_eq!(get("rail", "position").unwrap(), "center");
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn atomic_writes_leave_no_temporary_files() {
        let dir = std::env::temp_dir().join(format!("managr-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("x.json");
        write_atomic(&file, "{\"a\":1}").unwrap();
        write_atomic(&file, "{\"a\":2}").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":2}");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unclosed_comments_and_commas_in_arrays() {
        // An unclosed /* blanks to the end rather than leaking text.
        assert_eq!(strip_jsonc("1 /* open").trim(), "1");
        // Trailing commas go in arrays too, a comment between.
        let v: Value = serde_json::from_str(&strip_jsonc("[1, 2, // two\n]")).unwrap();
        assert_eq!(v, serde_json::json!([1, 2]));
        // A comma that's really a mistake stays one.
        assert!(parse("{ \"a\": [,] }").is_err());
    }

    #[test]
    fn comments_and_trailing_commas_are_allowed() {
        let text = "{\n  // the rail\n  \"rail\": { \"margin\": 5, /* pt */ },\n  // \"x\": 1,\n  \"url\": \"a//b\",\n}\n";
        let m = parse(text).unwrap();
        assert_eq!(m["rail"]["margin"], 5);
        assert_eq!(m["url"], "a//b");
        assert!(!m.contains_key("x"));
        // Errors still point at the original line.
        let e = parse("{\n  // note\n  \"a\": ,\n}").unwrap_err();
        assert!(e.starts_with("Line 3"), "{e}");
    }
}
#[cfg(test)]
mod cst {
    use super::*;

    #[test]
    fn the_rails_old_settings_move_once() {
        let file = scratch("migrate", "{}");
        let dir = file.parent().unwrap().to_path_buf();
        std::fs::write(dir.join("state.json"), r#"{ "rail_side": "left", "rail_margin": 10, "pinned": true, "order": ["a"] }"#).unwrap();
        migrate();
        assert_eq!(get("rail", "side"), Some(Value::from("left")));
        assert_eq!(get("rail", "margin"), Some(Value::from(10)));
        // The old "pinned" (names beside icons) is wide mode, gone: not moved.
        assert_eq!(get("rail", "wide"), None);
        // What isn't the rail's stays in state.json.
        assert_eq!(crate::state::get_strings("order"), ["a"]);
        // Cleared later, the rail's block doesn't come back from state.json.
        save_block("rail", "{}").unwrap();
        migrate();
        assert_eq!(get("rail", "side"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rail_sections_say_what_they_leave_out() {
        let block = |t: &str| parse(t).unwrap();
        assert_eq!(block_problem("rail", &block(r#"{ "side": "left" }"#)), None);
        assert_eq!(block_problem("calendar", &block(r#"{ "sections": 3 }"#)), None);
        assert!(block_problem("rail", &block(r#"{ "sections": 3 }"#)).unwrap().contains("isn't a list"));
        let ok = r#"{ "sections": [{ "apps": ["a.b.c"], "running": true }, { "items": ["trash"] }, { "mod": "calendar", "size": 40 }] }"#;
        assert_eq!(block_problem("rail", &block(ok)), None);
        // A `mod` that isn't a name is read past, as the rail does.
        assert_eq!(block_problem("rail", &block(r#"{ "sections": [{ "apps": [], "mod": null }] }"#)), None);
        assert!(block_problem("rail", &block(r#"{ "sections": [{ "mod": "" }] }"#)).is_some());
        let two = r#"{ "sections": [{ "apps": [], "running": true }, { "mod": "apps", "props": { "running": true } }, { "nope": 1 }, 5] }"#;
        let p = block_problem("rail", &block(two)).unwrap();
        assert!(p.contains("section 2: only the first"), "{p}");
        assert!(p.contains("section 3 isn't") && p.contains("section 4 isn't"), "{p}");
    }

    #[test]
    fn anchor_becomes_position() {
        let file = scratch("anchor", r#"{ "rail": { "anchor": "end", "side": "right" } }"#);
        crate::state::set("rail_moved", Value::Bool(true));
        migrate();
        assert_eq!(get("rail", "position"), Some(Value::from("end")));
        assert_eq!(get("rail", "anchor"), None);
        assert_eq!(get("rail", "side"), Some(Value::from("right")));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn comma_lands_after_the_value_with_accents_in_comments() {
        let file = scratch("accents", "{\n  \"rail\": {\n    // café, naïve: notes\n    \"side\": \"left\" // é\n  }\n}\n");
        let doc = crate::mods::settings_document("rail");
        assert!(doc.contains("\"side\": \"left\", // é"), "{doc}");
        assert!(parse(&doc).is_ok(), "{doc}");
        save_block("rail", &doc).unwrap();
        assert_eq!(get("rail", "side"), Some(Value::from("left")));
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_value_ending_in_a_comment_and_crlf_files_stay_valid() {
        let file = scratch("crlf", "{\r\n  \"rail\": {\r\n    \"side\": \"left\"\r\n  },\r\n  \"trash\": {}\r\n}\r\n");
        save_block("rail", "{\n  \"side\": \"right\"\n} // my note").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(parse(&text).is_ok(), "{text}");
        assert!(!text.contains("\r\n\n") && !text.replace("\r\n", "").contains('\n'), "mixed line endings: {text:?}");
        assert_eq!(get("rail", "side"), Some(Value::from("right")));
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn an_unreadable_file_is_never_written_over() {
        // A folder where the file should be: reading fails (not "missing").
        let dir = std::env::temp_dir().join(format!("managr-unreadable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TEST_PATH.with_borrow_mut(|p| *p = Some(dir.clone()));
        assert!(try_set("rail", "side", Value::from("left")).is_err());
        assert!(dir.is_dir());
        assert!(problem().is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_file_is_refused_not_rewritten() {
        let broken = "{ \"rail\": { \"side\": } }";
        let file = scratch("broken", broken);
        assert!(try_set("rail", "margin", Value::from(5)).is_err());
        assert!(try_set("rail", "side", Value::Null).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn edits_keep_comments_and_name_apps() {
        let file = std::env::temp_dir().join(format!("managr-settings-{}.json", std::process::id()));
        TEST_PATH.with_borrow_mut(|p| *p = Some(file.clone()));
        std::fs::write(&file, "{\n  // my note about the rail\n  \"rail\": {\n    \"side\": \"right\", // I like right\n    \"length\": 904\n  }\n}\n").unwrap();
        set("rail", "length", Value::from(700));
        set("rail", "margin", Value::from(10));
        set("windows", "pinned", serde_json::json!(["com.apple.Music"]));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("// my note about the rail") && text.contains("// I like right"), "{text}");
        assert!(text.contains("\"com.apple.Music\" // Music"), "{text}");
        // An editor save: a setting uncommented, with a note of its own.
        let doc = crate::mods::settings_document("rail");
        assert!(doc.contains("// \"hidden\": false,"), "{doc}");
        save_block("rail", &doc.replace("// \"hidden\": false,", "\"hidden\": true, // off for now")).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("// my note about the rail") && text.contains("// off for now"), "{text}");
        assert_eq!(get("rail", "length"), Some(Value::from(700)));
        assert_eq!(get("rail", "hidden"), Some(Value::from(true)));
        // Opened again after that save: each setting's comment appears once.
        let again = crate::mods::settings_document("rail");
        assert_eq!(again.matches("// \"position\":").count(), 1, "{again}");
        save_block("rail", &again).unwrap();
        assert_eq!(crate::mods::settings_document("rail").matches("// \"position\":").count(), 1);
        let text = std::fs::read_to_string(&file).unwrap();
        // A broken block is refused and the file left alone.
        assert!(save_block("rail", "{ \"side\": }").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let _ = std::fs::remove_file(&file);
        TEST_PATH.with_borrow_mut(|p| *p = None);
    }

    #[test]
    fn setting_and_unsetting_again_leaves_a_clean_file() {
        let file = scratch("round-trip", "{\n  \"rail\": {\n    // Which edge.\n    \"side\": \"left\",\n\n    // Icon size.\n    \"icon_size\": 44\n  }\n}\n");
        let once = |text: &str, line: &str| text.lines().filter(|l| l.trim() == line.trim()).count() <= 1;
        for value in [Value::from(48), Value::Null, Value::from(44), Value::Null, Value::from(40), Value::Null] {
            set("rail", "icon_size", value.clone());
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(parse(&text).is_ok(), "{text}");
            assert!(!text.replace([' ', '\n'], "").contains(",,"), "{text}");
            for line in text.lines().filter(|l| l.trim_start().starts_with("//")) {
                assert!(once(&text, line), "repeated {line:?}: {text}");
            }
            assert_eq!(get("rail", "icon_size"), (!value.is_null()).then_some(value));
            assert_eq!(get("rail", "side"), Some(Value::from("left")));
        }
        let _ = std::fs::remove_file(file);
    }
}
