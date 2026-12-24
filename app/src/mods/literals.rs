//! Literal styles in a mod's scripts: colours, sizes, radii and fonts that
//! a mod writes itself instead of reading `theme()` (the design's rule 1,
//! docs/design/2026-12-23/components.md §2). `managr check` warns about
//! them in any mod, and the tests fail if a built-in mod has one, so they
//! can't creep back.
//!
//! It reads the scripts as text, not as JavaScript, so it looks for the
//! shapes such a literal takes: a number in the arguments of a style
//! method (`.px(12)`, `.text_size(size * 0.28)`), a sized preset
//! (`.text_sm()`, `.rounded_md()`, `.p_2()`, `.border_1()`, `.shadow_lg()`),
//! a font named in `.font_family("…")`, a quoted hex colour or an `rgb(…)`.
//! 0 is never flagged, nor 1 and 2 used to multiply or divide (halving
//! something is geometry, not a size of its own).
//!
//! A literal that's justified says why in a comment with `literal:` and a
//! reason, on its line or the line before it:
//! `.size(Math.round(size * 0.8)) // literal: an app icon's tile is 80% of its box`.

use std::path::Path;

/// Style methods whose arguments are sizes, radii, weights or opacities.
const SIZED: &[&str] = &[
    "text_size", "line_height", "font_weight", "opacity", "rounded", "rounded_t", "rounded_b", "rounded_l", "rounded_r", "rounded_tl",
    "rounded_tr", "rounded_bl", "rounded_br", "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "w", "h",
    "min_w", "min_h", "max_w", "max_h", "size", "gap", "gap_x", "gap_y", "top", "bottom", "left", "right", "inset", "border", "border_t",
    "border_b", "border_l", "border_r", "border_x", "border_y",
];

/// Presets whose names carry a size (`gap_2`, `text_sm`): the family, then
/// whether a digit or a size word follows.
const PRESET_FAMILIES: &[&str] = &[
    "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap", "gap_x", "gap_y", "w", "h", "size", "min_w",
    "min_h", "max_w", "max_h", "top", "bottom", "left", "right", "inset", "border", "border_t", "border_b", "border_l", "border_r",
    "border_x", "border_y",
];
const PRESET_WORDS: &[&str] = &[
    "text_xs", "text_sm", "text_base", "text_lg", "text_xl", "text_2xl", "text_3xl", "text_4xl", "text_5xl", "font_thin", "font_light",
    "font_normal", "font_medium", "font_semibold", "font_bold", "font_extrabold", "font_black",
];

/// A mod's scripts (`.js` and `.mjs` beside its `main.js`, not Managr's
/// `managr/` copy), each literal as `file:line: what`.
pub fn literal_styles(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "js" || e == "mjs"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for (line, what) in scan(&text) {
            out.push(format!("{}:{line}: {what}", f.display()));
        }
    }
    out
}

/// The literals in one script: (line, what), lines from 1.
pub fn scan(text: &str) -> Vec<(usize, String)> {
    let src = Source::read(text);
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut push = |at: usize, what: String| {
        let line = src.line_of(at);
        if !src.allowed(line) && !found.iter().any(|(l, w)| *l == line && *w == what) {
            found.push((line, what));
        }
    };
    for &(at, ref s) in &src.strings {
        if is_hex_colour(s) {
            push(at, "a hard-coded colour; use a theme() role".into());
        }
    }
    let code = &src.code;
    let mut i = 0;
    while i < code.len() {
        if code[i] != b'.' {
            // `rgb(` and the like, outside a method call.
            if is_ident_start(code[i]) && (i == 0 || !is_ident(code[i - 1])) {
                let name = ident_at(code, i);
                if matches!(name, "rgb" | "rgba" | "hsl" | "hsla") && code.get(i + name.len()) == Some(&b'(') {
                    push(i, format!("{name}(…) is a hard-coded colour; use a theme() role"));
                }
                i += name.len().max(1);
                continue;
            }
            i += 1;
            continue;
        }
        let name = ident_at(code, i + 1);
        if name.is_empty() {
            i += 1;
            continue;
        }
        let open = i + 1 + name.len();
        if code.get(open) != Some(&b'(') {
            i = open;
            continue;
        }
        if name == "font_family" {
            let rest = skip_space(code, open + 1);
            if matches!(code.get(rest), Some(b'"' | b'\'' | b'`')) {
                push(i, "a font named outright; use theme().font".into());
            }
        } else if PRESET_WORDS.contains(&name) || is_sized_preset(name) {
            push(i, format!(".{name}() is a preset size; use theme() tokens"));
        } else if matches!(name, "bg" | "text_color" | "border_color" | "fill")
            && let Some(close) = matching(code, open)
            && code[open + 1..close].iter().find(|c| !c.is_ascii_whitespace()).is_some_and(|c| c.is_ascii_digit())
        {
            push(i, format!(".{name}() is given a colour of its own; use a theme() role"));
        } else if name.starts_with("shadow_") {
            push(i, format!(".{name}() is a shadow of its own; the design's one shadow is the rail's"));
        } else if SIZED.contains(&name)
            && let Some(close) = matching(code, open)
            && let Some(n) = bare_number(&code[open + 1..close])
        {
            push(i, format!(".{name}() is given {n}; use theme() tokens"));
        }
        i = open;
    }
    found.sort();
    found
}

/// `gap_2`, `rounded_md`, `border_1`, `size_6`: a family and a size after it
/// (`w_full`, `size_full`, `h_auto` aren't sizes).
fn is_sized_preset(name: &str) -> bool {
    if let Some(r) = name.strip_prefix("rounded_") {
        return !r.is_empty() && !SIZED.contains(&name);
    }
    // `_0` is no size, and `w_1_2`-style fractions are shares, not sizes.
    PRESET_FAMILIES.iter().any(|f| {
        name.strip_prefix(f).and_then(|r| r.strip_prefix('_')).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()) && r != "0" && !r.contains('_'))
    })
}

/// The first number in a call's arguments that's a size of its own, if any.
fn bare_number(args: &[u8]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let c = args[i];
        if is_ident(c) && !c.is_ascii_digit() {
            // Skip a whole identifier (`size2`, `x1`).
            while i < args.len() && is_ident(args[i]) {
                i += 1;
            }
            continue;
        }
        let starts = c.is_ascii_digit() || (c == b'.' && args.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && (i == 0 || !is_ident(args[i - 1])));
        if !starts {
            i += 1;
            continue;
        }
        let from = i;
        while i < args.len() && (args[i].is_ascii_alphanumeric() || args[i] == b'.' || args[i] == b'_') {
            i += 1;
        }
        let text = String::from_utf8_lossy(&args[from..i]).replace('_', "");
        let value: f64 = text.parse().unwrap_or(f64::NAN);
        if value == 0.0 {
            continue;
        }
        // 1 and 2 multiplying or dividing: halves, doubles, the whole.
        let before = args[..from].iter().rev().find(|c| !c.is_ascii_whitespace()).copied();
        let after = args[i..].iter().find(|c| !c.is_ascii_whitespace()).copied();
        let scales = matches!(before, Some(b'*' | b'/')) || after == Some(b'*') || after == Some(b'/');
        if (value == 1.0 || value == 2.0) && scales {
            continue;
        }
        // `1` alone means the whole (opacity, a flex share), not a size.
        if value == 1.0 && before.is_none_or(|b| matches!(b, b'(' | b',' | b'?' | b':')) && after.is_none_or(|a| matches!(a, b')' | b',' | b':')) {
            continue;
        }
        return Some(text);
    }
    None
}

fn is_hex_colour(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else { return false };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|c| c.is_ascii_hexdigit())
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'$'
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}

fn ident_at(code: &[u8], at: usize) -> &str {
    if !code.get(at).copied().is_some_and(is_ident_start) {
        return "";
    }
    let end = code[at..].iter().position(|&c| !is_ident(c)).map_or(code.len(), |n| at + n);
    std::str::from_utf8(&code[at..end]).unwrap_or("")
}

fn skip_space(code: &[u8], mut at: usize) -> usize {
    while code.get(at).is_some_and(|c| c.is_ascii_whitespace()) {
        at += 1;
    }
    at
}

/// The `)` that closes the `(` at `open`.
fn matching(code: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, &c) in code.iter().enumerate().skip(open) {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// A script with its comments and the insides of its strings blanked out
/// (quotes kept, lines kept), the strings it has, and the lines a
/// `literal:` comment allows.
struct Source {
    code: Vec<u8>,
    /// Each string literal's text (escapes as written), by where it starts.
    strings: Vec<(usize, String)>,
    /// Where each line starts.
    lines: Vec<usize>,
    allowed: Vec<usize>,
}

impl Source {
    fn read(text: &str) -> Source {
        let b = text.as_bytes();
        let mut code = b.to_vec();
        let mut strings = Vec::new();
        let mut allowed = Vec::new();
        let lines: Vec<usize> = std::iter::once(0).chain(b.iter().enumerate().filter(|(_, c)| **c == b'\n').map(|(k, _)| k + 1)).collect();
        let line_of = |at: usize| lines.partition_point(|&s| s <= at);
        let blank = |code: &mut Vec<u8>, from: usize, to: usize| {
            for c in &mut code[from..to] {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
        };
        let mut i = 0;
        // The last character that wasn't space or a comment: whether a `/`
        // starts a regular expression or divides.
        let mut last: u8 = b'(';
        while i < b.len() {
            let c = b[i];
            if c == b'/' && b.get(i + 1) == Some(&b'/') {
                let end = b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |n| i + n);
                let comment = String::from_utf8_lossy(&b[i + 2..end]);
                if let Some((_, why)) = comment.split_once("literal:")
                    && !why.trim().is_empty()
                {
                    // Its own line; and the next, when it's alone on its line.
                    let l = line_of(i);
                    let alone = b[lines[l - 1]..i].iter().all(|c| c.is_ascii_whitespace());
                    allowed.push(l);
                    if alone {
                        allowed.push(l + 1);
                    }
                }
                blank(&mut code, i, end);
                i = end;
            } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
                let end = b[i + 2..].windows(2).position(|w| w == b"*/").map_or(b.len(), |n| i + 2 + n + 2);
                blank(&mut code, i, end);
                i = end;
            } else if matches!(c, b'"' | b'\'' | b'`') {
                let mut k = i + 1;
                while k < b.len() && b[k] != c {
                    if b[k] == b'\\' {
                        k += 1;
                    }
                    k += 1;
                }
                let end = k.min(b.len());
                strings.push((i, String::from_utf8_lossy(&b[i + 1..end]).into_owned()));
                blank(&mut code, i + 1, end);
                i = end + 1;
                last = c;
            } else if c == b'/' && matches!(last, b'(' | b',' | b'=' | b':' | b'[' | b'!' | b'&' | b'|' | b'?' | b'{' | b'}' | b';') {
                // A regular expression: to its closing slash.
                let mut k = i + 1;
                let mut class = false;
                while k < b.len() && b[k] != b'\n' {
                    match b[k] {
                        b'\\' => k += 1,
                        b'[' => class = true,
                        b']' => class = false,
                        b'/' if !class => break,
                        _ => {}
                    }
                    k += 1;
                }
                let end = k.min(b.len());
                blank(&mut code, i + 1, end);
                i = end + 1;
                last = b'/';
            } else {
                if !c.is_ascii_whitespace() {
                    last = c;
                }
                i += 1;
            }
        }
        Source { code, strings, lines, allowed }
    }

    fn line_of(&self, at: usize) -> usize {
        self.lines.partition_point(|&s| s <= at)
    }

    fn allowed(&self, line: usize) -> bool {
        self.allowed.contains(&line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whats(text: &str) -> Vec<usize> {
        let mut lines: Vec<usize> = scan(text).into_iter().map(|(l, _)| l).collect();
        lines.dedup();
        lines
    }

    #[test]
    fn literals_are_found() {
        let text = [
            "const t = theme();",                              // 1
            "div().px(12).text_color(t.fg)",                   // 2: a size
            "div().px(c.row.paddingX).gap(t.space[\"2\"])",    // 3: tokens
            "div().text_sm().rounded_md()",                    // 4: presets
            "div().font_family(\"Comic Sans MS\")",            // 5: a font
            "const red = \"#ff0000\";",                        // 6: a colour
            "div().size(Math.round(size * 0.8))",              // 7: a ratio
            "div().w(size / 2).opacity(1).flex_1().w_full()",  // 8: fine
            "div().size(Math.round(size * 0.8)) // literal: an app icon's tile", // 9: allowed
            "// literal: the next line's ratio is the icon's",  // 10
            "div().rounded(size * 0.175)",                     // 11: allowed by 10
            "// #fff in a comment, and \"#ffff\" too",        // 12: a comment
            "div().shadow_lg().border_1().border_color(t.border)", // 13
            "div().mt(-2).w(`${done * 100}%`)",                // 14: -2
            "const re = /\"[0-9]+/; div().px(r.paddingX)",     // 15: a regex
            "div().bg(rgb(0x112233))",                         // 16
            "div().h(t.component.line.width).w(x2)",           // 17: fine
            "div().px(12) // literal: this line only",          // 18: allowed
            "div().px(12)",                                     // 19: not by 18
            "div().top_0().min_w_0().w_1_2().p_2()",            // 20: p_2
            "div().bg(0x112233).text_color(t.fg)",              // 21: a number
        ]
        .join("\n");
        assert_eq!(whats(&text), vec![2, 4, 5, 6, 7, 13, 14, 16, 19, 20, 21]);
    }

    #[test]
    fn a_reason_is_needed() {
        assert_eq!(whats("div().px(12) // literal:"), vec![1]);
        assert_eq!(whats("div().px(12) // literal: the Dock's"), Vec::<usize>::new());
    }

    #[test]
    fn built_in_mods_use_only_tokens() {
        let mut all = Vec::new();
        for entry in std::fs::read_dir(super::super::builtin_dir()).unwrap().flatten() {
            if entry.path().join("mod.json").is_file() {
                all.extend(literal_styles(&entry.path()));
            }
        }
        assert!(all.is_empty(), "built-in mods write their own styles (read theme(), or say why with a `// literal:` comment):\n{}", all.join("\n"));
    }
}
