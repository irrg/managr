//! What an `appleScript()` call may run: scripts that only talk to apps the
//! mod declared (`automation:<bundle id>`, or `automation:*`), with no way
//! out to shell commands, other scripts, files or Objective-C. Anything this
//! can't read with confidence is refused.

/// A piece of a script, with comments gone.
#[derive(Debug, PartialEq)]
enum Tok {
    /// A word, lowercased.
    Word(String),
    /// A string literal's contents.
    Str(String),
    Sym(char),
}

fn tokens(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied();
        // Only ASCII whitespace outside strings: others (a line separator,
        // say) could end a comment for AppleScript but not for this.
        if ch.is_whitespace() && !ch.is_ascii() {
            return Err(format!("it uses {ch:?}, which mods' scripts can't"));
        }
        if ch.is_ascii_whitespace() || ch == '¬' {
            i += 1;
        } else if (ch == '-' && next == Some('-')) || ch == '#' {
            while i < c.len() && c[i] != '\n' && c[i] != '\r' {
                if c[i].is_whitespace() && !c[i].is_ascii() {
                    return Err(format!("it uses {:?}, which mods' scripts can't", c[i]));
                }
                i += 1;
            }
        } else if ch == '(' && next == Some('*') {
            // Block comments nest.
            let mut depth = 0;
            loop {
                if i + 1 >= c.len() {
                    return Err("a comment never ends".into());
                }
                if c[i] == '(' && c[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c[i + 1] == ')' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else if c[i] == '"' || (c[i].is_whitespace() && !c[i].is_ascii()) {
                    // AppleScript reads strings inside comments: too easy
                    // to read differently.
                    return Err(format!("it uses {:?} in a comment, which mods' scripts can't", c[i]));
                } else {
                    i += 1;
                }
            }
        } else if ch == '"' {
            let mut s = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None => return Err("a string never ends".into()),
                    Some('"') => break,
                    Some('\\') => {
                        s.extend(c.get(i + 1));
                        i += 2;
                    }
                    Some(&x) => {
                        s.push(x);
                        i += 1;
                    }
                }
            }
            i += 1;
            out.push(Tok::Str(s));
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            let start = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Word(c[start..i].iter().collect::<String>().to_ascii_lowercase()));
        } else if ch.is_ascii() && ch != '|' {
            out.push(Tok::Sym(ch));
            i += 1;
        } else {
            // «raw codes», |any identifier|, curly quotes and the like.
            return Err(format!("it uses {ch:?}, which mods' scripts can't"));
        }
    }
    Ok(out)
}

/// Phrases a mod's script may not use: shell commands, other scripts,
/// Objective-C, files, the clipboard, other machines.
const FORBIDDEN: &[&[&str]] = &[
    &["do", "shell", "script"],
    &["run", "script"],
    &["load", "script"],
    &["store", "script"],
    &["osascript"],
    &["scripting", "additions"],
    &["use"],
    &["current", "application"],
    &["open", "for", "access"],
    &["open", "location"],
    &["read"],
    &["write"],
    &["system", "attribute"],
    &["clipboard"],
    &["machine"],
    &["call", "method"],
    &["default", "answer"],
    &["choose", "file"],
    &["list", "folder"],
    &["info", "for"],
    &["mount", "volume"],
    &["system", "info"],
];

/// Phrases that run code an app is given (a shell command in Terminal,
/// JavaScript in a web page, a shortcut): only with "runCode" declared.
const RUNS_CODE: &[&[&str]] = &[&["do", "script"], &["javascript"], &["execute"], &["run", "shortcut"]];

/// The capability that allows RUNS_CODE.
pub const RUN_CODE: &str = "runCode";

/// Why a script runs code it's given, if it does: RUNS_CODE, or `create
/// window … command` (Terminal, iTerm). iTerm's `write text` is refused
/// anyway, with `write`.
fn runs_code(toks: &[Tok]) -> Option<String> {
    let word = |i: usize| match toks.get(i) {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    for i in 0..toks.len() {
        for phrase in RUNS_CODE {
            if phrase.iter().enumerate().all(|(k, p)| word(i + k) == Some(p)) {
                return Some(phrase.join(" "));
            }
        }
        if word(i) == Some("create") && (i + 1..i + 12).any(|k| word(k) == Some("command")) {
            return Some("create … command".into());
        }
    }
    None
}

/// One app a script talks to, as written.
#[derive(Debug, PartialEq)]
pub enum Target {
    Name(String),
    Id(String),
}

/// The apps a script talks to, or why it's refused.
pub fn targets(src: &str) -> Result<Vec<Target>, String> {
    let toks = tokens(src)?;
    let word = |i: usize| match toks.get(i) {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    for (i, _) in toks.iter().enumerate() {
        for phrase in FORBIDDEN {
            if phrase.iter().enumerate().all(|(k, p)| word(i + k) == Some(p)) {
                return Err(format!("mods' scripts can't use \"{}\"", phrase.join(" ")));
            }
        }
    }
    let mut out = Vec::new();
    for (i, _) in toks.iter().enumerate() {
        if !matches!(word(i), Some("application" | "app")) {
            continue;
        }
        // System Events' and Finder's classes, not targets.
        if matches!(word(i + 1), Some("process" | "processes" | "file")) {
            continue;
        }
        match (toks.get(i + 1), toks.get(i + 2)) {
            (Some(Tok::Str(name)), _) => out.push(Target::Name(name.clone())),
            (Some(Tok::Word(w)), Some(Tok::Str(id))) if w == "id" => out.push(Target::Id(id.clone())),
            _ => return Err("it names an app other than by a plain \"Name\" or id \"bundle id\"".into()),
        }
    }
    if out.is_empty() {
        return Err("it doesn't name the app it talks to (tell application \"Name\")".into());
    }
    Ok(out)
}

/// Ok if every app the script talks to is declared, `resolve` turning an
/// app's name into its bundle id.
pub fn check(src: &str, declared: &[String], resolve: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    let list = targets(src)?;
    if !declared.iter().any(|d| d == RUN_CODE)
        && let Some(p) = runs_code(&tokens(src)?)
    {
        return Err(format!("it runs code (\"{p}\"), which needs \"{RUN_CODE}\" declared"));
    }
    let any = declared.iter().any(|d| d == "automation:*");
    for t in list {
        // Never Managr or its tiles, even under automation:*: a script
        // could quit it, which no mod you add may (MAN-39).
        let managr = |id: &str| {
            let id = id.trim().to_ascii_lowercase();
            id == crate::pin::MANAGR || id.starts_with(&format!("{}.", crate::pin::MANAGR))
        };
        if let Target::Name(n) = &t
            && (n.trim().eq_ignore_ascii_case("Managr") || resolve(n).is_some_and(|id| managr(&id)))
        {
            return Err(format!("it talks to Managr ({n:?}), which no mod's script may"));
        }
        if let Target::Id(id) = &t
            && managr(id)
        {
            return Err(format!("it talks to Managr ({id}), which no mod's script may"));
        }
        // Under automation:* too, a name must be an installed app's: one
        // that doesn't resolve could still reach Managr (MAN-39).
        if any {
            if let Target::Name(n) = &t
                && !n.eq_ignore_ascii_case("System Events")
                && resolve(n).is_none()
            {
                return Err(format!("no app named {n:?} is installed"));
            }
            continue;
        }
        let id = match &t {
            Target::Id(id) => id.clone(),
            Target::Name(n) if n.eq_ignore_ascii_case("System Events") => "com.apple.systemevents".into(),
            Target::Name(n) => resolve(n).ok_or_else(|| format!("no app named {n:?} is installed"))?,
        };
        if !declared.iter().any(|d| d.strip_prefix("automation:").is_some_and(|b| b.eq_ignore_ascii_case(&id))) {
            return Err(format!("it talks to {id} without declaring \"automation:{id}\""));
        }
    }
    Ok(())
}

/// An installed app's bundle id, from its name (or path), as macOS finds it.
pub fn bundle_id(name: &str) -> Option<String> {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2_foundation::{NSBundle, NSString};
    let path: Option<Retained<NSString>> = if name.starts_with('/') {
        Some(NSString::from_str(name))
    } else {
        let workspace: *mut objc2::runtime::AnyObject = unsafe { msg_send![objc2::class!(NSWorkspace), sharedWorkspace] };
        let n = NSString::from_str(name);
        unsafe { msg_send![workspace, fullPathForApplication: &*n] }
    };
    let bundle = NSBundle::bundleWithPath(&*path?)?;
    bundle.bundleIdentifier().map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn known(name: &str) -> Option<String> {
        match name {
            "Music" => Some("com.apple.Music".into()),
            "Finder" => Some("com.apple.finder".into()),
            _ => None,
        }
    }

    #[test]
    fn escapes_are_refused() {
        let music = caps(&["automation:com.apple.Music", "automation:*"]);
        for bad in [
            "do shell script \"id\"",
            "tell application \"Music\" to DO   Shell\n Script \"id\"",
            "tell application \"Music\" to do (* hi *) shell script \"x\"",
            "tell application \"Music\" to do ¬\n shell script \"x\"",
            "run script \"x\"",
            "load script file \"x\"",
            "tell application \"Music\"\nstore script x in \"y\"\nend tell",
            "tell application \"Music\" to «event sysoexec» \"id\"",
            "use framework \"Foundation\"\ntell application \"Music\" to play",
            "use scripting additions",
            "tell current application to play",
            "tell application \"Music\" to |do shell script| \"x\"",
            "tell application \"Music\" to read file \"x\"",
            "tell application \"Music\" to play (* unterminated",
            "tell application \"Music to play",
            "tell application \"Music\" of machine \"eppc://x\" to play",
            "osascript",
        ] {
            assert!(check(bad, &music, known).is_err(), "{bad}");
        }
        // In strings and comments, words are just text.
        assert!(check("tell application \"Music\" to search \"do shell script\" -- run script", &music, known).is_ok());
    }

    #[test]
    fn every_target_is_declared() {
        let music = caps(&["automation:com.apple.Music"]);
        assert!(check("tell application \"Music\" to play", &music, known).is_ok());
        assert!(check("tell app id \"com.apple.music\" to play", &music, known).is_ok());
        assert!(check("tell application \"Music\" to tell application \"Finder\" to empty trash", &music, known).is_err());
        assert!(check("tell application \"System Events\" to keystroke \"a\"", &music, known).is_err());
        assert!(check("tell application \"System Events\" to get name of every application process", &caps(&["automation:com.apple.systemevents"]), known).is_ok());
        assert!(check("tell application \"Nope\" to play", &music, known).is_err());
        // No target, or one only known at run time.
        assert!(check("return 1", &music, known).is_err());
        assert!(check("set a to \"Finder\"\ntell application a to empty trash", &music, known).is_err());
        assert!(check("tell application (\"Fin\" & \"der\") to empty trash", &music, known).is_err());
        // automation:* allows any app, not the escapes.
        assert!(check("tell application \"Finder\" to empty trash", &caps(&["automation:*"]), known).is_ok());
        assert!(check("display dialog 1", &caps(&["automation:*"]), known).is_err());
    }

    #[test]
    fn no_script_talks_to_managr() {
        let named = |n: &str| match n {
            "Wi-Fi" => Some("dev.irrg.managr.tile.wifi".to_string()),
            "Quitter" => Some("DEV.IRRG.MANAGR".to_string()),
            other => known(other),
        };
        for declared in [caps(&["automation:*"]), caps(&["automation:dev.irrg.managr", "automation:dev.irrg.managr.tile.wifi"])] {
            for bad in [
                "tell application \"Managr\" to quit",
                "tell application \"managr\" to quit",
                "tell application id \"dev.irrg.managr\" to quit",
                "tell application id \"Dev.Irrg.Managr\" to quit",
                "tell application \"Wi-Fi\" to quit",
                "tell application \"Quitter\" to quit",
            ] {
                assert!(check(bad, &declared, named).unwrap_err().contains("Managr"), "{bad}");
            }
        }
        assert!(check("tell application \"Finder\" to empty trash", &caps(&["automation:*"]), named).is_ok());
        // A name no installed app has: refused under automation:* too.
        assert!(check("tell application \"Managr.app\" to quit", &caps(&["automation:*"]), named).is_err());
    }

    #[test]
    fn running_code_needs_run_code() {
        let term = |n: &str| match n {
            "Terminal" => Some("com.apple.Terminal".to_string()),
            "Google Chrome" => Some("com.google.Chrome".to_string()),
            // Under automation:* a name must still be an installed app's.
            "Safari" => Some("com.apple.Safari".to_string()),
            "Shortcuts Events" => Some("com.apple.shortcuts.events".to_string()),
            "iTerm" => Some("com.googlecode.iterm2".to_string()),
            _ => None,
        };
        let all = caps(&["automation:*"]);
        let with = caps(&["automation:*", "runCode"]);
        for s in [
            "tell application \"Terminal\" to do script \"id\"",
            "tell application \"Terminal\" to create window with default profile command \"id\"",
            "tell application \"Safari\" to do JavaScript \"x\" in document 1",
            "tell application \"Google Chrome\" to execute front window's active tab javascript \"x\"",
            "tell application \"Shortcuts Events\" to run shortcut \"x\"",
        ] {
            assert!(check(s, &all, term).is_err(), "{s}");
            assert!(check(s, &with, term).is_ok(), "{s}");
        }
        // Never, even with runCode.
        assert!(check("tell application \"iTerm\" to write text \"id\"", &with, term).is_err());
    }

    #[test]
    fn hard_to_read_scripts_are_refused() {
        let music = caps(&["automation:com.apple.Music"]);
        for bad in [
            "tell application \"Music\" to play (* \" *) \" *)",
            "tell application \"Music\" to play -- x\u{2028}do shell script \"id\"",
            "tell application \"Music\"\u{00a0}to play",
            "tell application \"Music\" to display dialog \"x\" default answer \"\"",
            "tell application \"Music\" to choose file",
            "tell application \"Music\" to list folder \"/\"",
            "tell application \"Music\" to info for \"/\"",
            "tell application \"Music\" to mount volume \"smb://x\"",
            "tell application \"Music\" to system info",
        ] {
            assert!(check(bad, &music, known).is_err(), "{bad}");
        }
        // Non-ASCII spaces in strings are just text.
        assert!(check("tell application \"Music\" to search \"a\u{00a0}b\"", &music, known).is_ok());
    }

    /// The template strings in a mod's JS that hold a script.
    fn scripts(js: &str) -> Vec<String> {
        js.split('`').skip(1).step_by(2).filter(|s| s.contains("application \"")).map(|s| {
            // ${…} stands for a word.
            let mut out = String::new();
            let mut rest = s;
            while let Some((a, b)) = rest.split_once("${") {
                out.push_str(a);
                out.push_str("play");
                rest = b.split_once('}').map(|x| x.1).unwrap_or_default();
            }
            out + rest
        }).collect()
    }

    /// The built-in mods' scripts pass with what they declare.
    #[test]
    fn built_ins_scripts_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
        let mut seen = 0;
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let dir = entry.path();
            let declared: Vec<String> = crate::mods::capabilities_with_why_in(&dir).into_iter().map(|(n, _)| n).collect();
            for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                if f.path().extension().is_none_or(|e| e != "js") {
                    continue;
                }
                for s in scripts(&std::fs::read_to_string(f.path()).unwrap_or_default()) {
                    seen += 1;
                    assert!(check(&s, &declared, |n| bundle_id(n).or_else(|| known(n))).is_ok(), "{}: {s}\n{:?}", dir.display(), check(&s, &declared, known));
                }
            }
        }
        assert!(seen >= 4, "found {seen} scripts");
    }
}
