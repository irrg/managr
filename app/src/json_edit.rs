//! JSON in the settings editor: colors for keys, strings, numbers and
//! literals, folding at braces and brackets, and the parse error (if any)
//! marked where it is. The editor is herdr's (gpui-component's); this only
//! feeds it.

use std::ops::Range;
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, HighlightStyle, Hsla, SharedString, Window};
use gpui_base::input::{
    Diagnostic, DiagnosticColors, EditorState, FoldRange, HighlightStyleResolver, InputEditorStyle, InputEdit,
    InputHighlighter, Position, Rope,
};

/// What each piece of JSON is, by the names the styles below answer.
pub fn tokens(text: &str) -> Vec<(Range<usize>, &'static str)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            // Comments, to the end of the line or the closing */.
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let start = i;
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                out.push((start..i, "comment"));
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let start = i;
                i += 2;
                while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                    i += 1;
                }
                i = (i + 2).min(b.len());
                out.push((start..i, "comment"));
            }
            b'"' => {
                let start = i;
                i += 1;
                // An unclosed string ends with its line, not the file.
                while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i = (i + 1).min(b.len());
                // A string followed by a colon is a key.
                let mut j = i;
                while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                    j += 1;
                }
                out.push((start..i, if j < b.len() && b[j] == b':' { "property" } else { "string" }));
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                while i < b.len() && matches!(b[i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    i += 1;
                }
                out.push((start..i, "number"));
            }
            b't' | b'f' | b'n' => {
                let rest = &text[i..];
                let word = ["true", "false", "null"].into_iter().find(|w| rest.starts_with(w));
                match word {
                    Some(w) => {
                        out.push((i..i + w.len(), "constant"));
                        i += w.len();
                    }
                    None => i += 1,
                }
            }
            b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                out.push((i..i + 1, "punctuation"));
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// Lines a brace or bracket opens and closes on, for folding.
fn folds(text: &str) -> Vec<FoldRange> {
    let text = &crate::settings::strip_jsonc(text);
    let mut open = Vec::new();
    let mut out = Vec::new();
    let mut line = 0;
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            if c == '\n' {
                line += 1;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' => open.push(line),
            '}' | ']' => {
                if let Some(start) = open.pop()
                    && line > start
                {
                    out.push(FoldRange::new(start, line));
                }
            }
            '\n' => line += 1,
            _ => {}
        }
    }
    out.sort_by_key(|f| f.start_line);
    out
}

struct Highlighter {
    tokens: Vec<(Range<usize>, &'static str)>,
    folds: Vec<FoldRange>,
}

impl InputHighlighter for Highlighter {
    fn language(&self) -> SharedString {
        "json".into()
    }

    fn update(&mut self, _edit: Option<InputEdit>, text: &Rope, folding: bool, _: &mut Window, _: &mut Context<EditorState>) {
        let text = text.to_string();
        self.tokens = tokens(&text);
        self.folds = if folding { folds(&text) } else { Vec::new() };
    }

    fn styles(&self, range: &Range<usize>, resolver: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        let first = self.tokens.partition_point(|(r, _)| r.end <= range.start);
        let mut runs = Vec::new();
        let mut cursor = range.start;
        for (r, name) in &self.tokens[first..] {
            if r.start >= range.end {
                break;
            }
            let (start, end) = (r.start.max(range.start), r.end.min(range.end));
            if start >= end || end <= cursor {
                continue;
            }
            if cursor < start {
                runs.push((cursor..start, HighlightStyle::default()));
            }
            runs.push((start..end, resolver.style(name).unwrap_or_default()));
            cursor = end;
        }
        if cursor < range.end {
            runs.push((cursor..range.end, HighlightStyle::default()));
        }
        runs
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        self.folds.clone()
    }
}

/// The colors, for light or dark.
struct Styles {
    dark: bool,
}

impl HighlightStyleResolver for Styles {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        let hex = |c: u32| -> Hsla { gpui::rgb(c).into() };
        let color = match (name, self.dark) {
            ("property", false) => hex(0x8a3ffc),
            ("property", true) => hex(0xc4a7ff),
            ("string", false) => hex(0x1a7f37),
            ("string", true) => hex(0x8ddb8c),
            ("number", false) => hex(0xb35900),
            ("number", true) => hex(0xf0b072),
            ("constant", false) => hex(0x0969da),
            ("constant", true) => hex(0x79c0ff),
            ("punctuation", _) => crate::palette::p().muted,
            ("comment", _) => crate::palette::p().dim,
            _ => return None,
        };
        Some(HighlightStyle { color: Some(color), ..Default::default() })
    }
}

/// A JSON editor's state: colors, folding, and the error marked as you type.
pub fn editor(text: String, window: &mut Window, cx: &mut gpui::App) -> Entity<EditorState> {
    let dark = crate::palette::p().dark;
    let state = cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language("json").line_number(true).folding(true).soft_wrap(false);
        state.set_highlighter_factory(
            std::rc::Rc::new(|_| Some(Box::new(Highlighter { tokens: Vec::new(), folds: Vec::new() }) as Box<dyn InputHighlighter>)),
            cx,
        );
        state.set_editor_style(InputEditorStyle {
            highlight_styles: Arc::new(Styles { dark }),
            diagnostics: DiagnosticColors {
                error: gpui::rgb(0xe5484d).into(),
                warning: gpui::rgb(0xd29922).into(),
                info: crate::palette::p().muted,
                hint: crate::palette::p().dim,
            },
            ..Default::default()
        });
        state
    });
    state.update(cx, |st, cx| st.set_value(text, window, cx));
    mark_errors(&state, cx);
    state
}

/// Marks where the text stops being valid JSON (one error at a time, as the
/// parser stops at the first). Returns the error in words, if any.
pub fn mark_errors(state: &Entity<EditorState>, cx: &mut gpui::App) -> Option<String> {
    state.update(cx, |st, cx| {
        let text = st.value().to_string();
        let error = crate::settings::parse(&text).err();
        let plain = crate::settings::strip_jsonc(&text);
        let at = (!plain.trim().is_empty()).then(|| serde_json::from_str::<serde_json::Value>(&plain).err()).flatten();
        if let Some(set) = st.diagnostics_mut() {
            set.clear();
            if let (Some(e), Some(msg)) = (at, error.clone()) {
                let line = e.line().saturating_sub(1) as u32;
                let col = e.column().saturating_sub(1) as u32;
                set.push(
                    Diagnostic::new(Position::new(line, col)..Position::new(line, col + 1), msg)
                        .with_severity(gpui_base::input::DiagnosticSeverity::Error),
                );
            }
        }
        cx.notify();
        error
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_strings_numbers_and_literals() {
        let t = tokens(r#"{"a": "b", "n": -1.5, "x": [true, null]}"#);
        let kinds: Vec<&str> = t.iter().map(|(_, k)| *k).filter(|k| *k != "punctuation").collect();
        assert_eq!(kinds, ["property", "string", "property", "number", "property", "constant", "constant"]);
    }

    #[test]
    fn folds_follow_braces_across_lines() {
        let f = folds("{\n  \"a\": [\n    1\n  ],\n  \"s\": \"{\"\n}\n");
        assert_eq!(f.iter().map(|r| (r.start_line, r.end_line)).collect::<Vec<_>>(), [(0, 5), (1, 3)]);
    }
}
