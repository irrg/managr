//! The settings document Preferences edits for a mod.

use super::*;

/// What a commented-out setting shows: its example when it has one (null,
/// an empty list or a short default says little about what a setting
/// takes), else its default.
pub(super) fn shown_value(field: &serde_json::Value) -> &serde_json::Value {
    field.get("example").or_else(|| field.get("default")).unwrap_or(&serde_json::Value::Null)
}

/// A mod's block for the editor, as it is in settings.json (comments and
/// all), with each setting it declares but you haven't written yet added as
/// a commented-out line at its default, its description above it.
/// Uncomment one to set it. A mod with no block yet gets all of them.
/// Whether a setting is offered: it needs no provider, or the one it needs
/// is on. A setting that needs another setting (`"needs": "length"`) is
/// always offered: Preferences only greys its control until that one's on.
pub(super) fn shown_without_provider(field: &serde_json::Value, on: impl Fn(&str) -> bool) -> bool {
    field.get("needs").and_then(|n| n.as_str()).filter(|n| KINDS.contains(n)).is_none_or(on)
}

pub fn settings_document(name: &str) -> String {
    let mut schema = manifest(name).get("settings").and_then(|x| x.as_object()).cloned().unwrap_or_default();
    // Settings that mean something only with a provider (`"needs":
    // "spaces"`) aren't offered without one; any you set stay as written.
    schema.retain(|_, field| shown_without_provider(field, |k| provider(k).is_some()));
    let mine = crate::settings::get_block(name);
    let wrap = |text: &str| -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            if lines.last().unwrap().len() + word.len() > 72 && !lines.last().unwrap().is_empty() {
                lines.push(String::new());
            }
            let l = lines.last_mut().unwrap();
            if !l.is_empty() {
                l.push(' ');
            }
            l.push_str(word);
        }
        lines.into_iter().filter(|l| !l.is_empty()).map(|l| format!("  // {l}")).collect()
    };
    let about = |field: &serde_json::Value| -> Vec<String> {
        let mut about = field.get("title").and_then(|x| x.as_str()).unwrap_or("").trim_end_matches('.').to_string();
        if let Some(opts) = field.get("options").and_then(|x| x.as_array()) {
            let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
            about = format!("{about}. One of {}", opts.join(", "));
        }
        if let Some(unit) = field.get("unit").and_then(|x| x.as_str()) {
            about = format!("{about}. In {unit}");
        }
        if about.is_empty() {
            return Vec::new();
        }
        wrap(&format!("{about}."))
    };
    // `"key": value,` at the block's depth, commented out or not.
    let entry = |key: &str, v: &serde_json::Value, commented: bool| -> String {
        let text = format!("\"{key}\": {},", crate::settings::layout(v, 1, true));
        text.lines()
            .map(|l| if commented { format!("  // {l}") } else { format!("  {l}") })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // Already in the block as a comment (from an earlier save): not again.
    // Settings already in the block as comments (from an earlier save),
    // however they're spaced: not added again.
    let commented: Vec<String> = crate::settings::block_text(name)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("//"))
        .filter_map(|l| l.trim_start().strip_prefix('"'))
        .filter_map(|l| l.split_once('"').filter(|(_, after)| after.trim_start().starts_with(':')).map(|(k, _)| k.to_string()))
        .collect();
    let missing: Vec<String> = schema
        .iter()
        .filter(|(key, _)| !mine.contains_key(*key) && !commented.contains(key))
        .map(|(key, field)| {
            let mut block = about(field);
            block.push(entry(key, shown_value(field), true));
            block.join("\n")
        })
        .collect();
    // Written before: as it is, the missing ones added before its closing
    // brace (after a comma, so uncommenting one can't break it).
    if let Some(text) = crate::settings::block_text(name) {
        // A setting you've set with no comment above it gets its
        // description, so what it takes is never a guess.
        // Keys are found in the text with comments blanked out (so a
        // commented line or a /* */ block never counts), at the block's own
        // indentation (its first line's), whatever that is.
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let mut plain: Vec<String> = crate::settings::strip_jsonc(&text).lines().map(String::from).collect();
        let indent = plain.iter().skip(1).find(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).unwrap_or(2);
        let mut i = 0;
        while i < lines.len() {
            let line = plain.get(i).cloned().unwrap_or_default();
            let lead = line.len() - line.trim_start().len();
            let key = (lead == indent)
                .then(|| line.trim_start().strip_prefix('"'))
                .flatten()
                .and_then(|rest| rest.split_once('"'))
                .filter(|(_, after)| after.trim_start().starts_with(':'))
                .map(|(k, _)| k.to_string());
            if let Some(key) = key
                && let Some(field) = schema.get(&key)
            {
                let above = lines[..i].iter().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim_start().starts_with("//")).unwrap_or(false);
                if !above {
                    let mut doc = about(field);
                    // Space it from the setting before, as generated ones are.
                    if i > 1 && !lines[i - 1].trim().is_empty() {
                        doc.insert(0, String::new());
                    }
                    let n = doc.len();
                    plain.splice(i..i, doc.iter().map(|_| String::new()));
                    lines.splice(i..i, doc);
                    i += n;
                }
            }
            i += 1;
        }
        let text = lines.join("\n");
        if missing.is_empty() {
            return format!("{text}\n");
        }
        // Counted in characters throughout: blanking comments keeps each
        // character's place, not each byte's (an "é" in a comment).
        let chars: Vec<char> = text.chars().collect();
        // Comments blanked, commas kept: a trailing comma already there
        // counts (blanked too, a second one went in after it).
        let blank: Vec<char> = crate::settings::strip_comments(&text).chars().collect();
        let Some(close) = blank.iter().rposition(|c| *c == '}') else { return format!("{text}\n") };
        let last = blank[..close].iter().rposition(|c| !c.is_whitespace());
        // The comma goes right after the last value, before any comment
        // that trails it on its line.
        let needs_comma = last.is_some_and(|i| !matches!(blank[i], '{' | ','));
        let head: String = match last {
            Some(i) if needs_comma => {
                let after: String = chars[i + 1..close].iter().collect();
                format!("{},{}", chars[..=i].iter().collect::<String>(), after.trim_end())
            }
            _ => chars[..close].iter().collect::<String>().trim_end().to_string(),
        };
        return format!("{head}\n\n{}\n}}\n", missing.join("\n\n"));
    }
    let mut parts = Vec::new();
    for (key, field) in &schema {
        let mut block = about(field);
        block.push(entry(key, shown_value(field), true));
        parts.push(block.join("\n"));
    }
    if parts.is_empty() {
        return "{\n  // This mod has no settings.\n}\n".into();
    }
    format!("{{\n{}\n}}\n", parts.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_settings_show_only_with_their_provider() {
        let field = serde_json::json!({ "needs": "spaces", "title": "Your spaces" });
        assert!(!shown_without_provider(&field, |_| false));
        assert!(shown_without_provider(&field, |k| k == "spaces"));
        assert!(shown_without_provider(&serde_json::json!({ "title": "Side" }), |_| false));
        // Needing another setting isn't needing a provider.
        assert!(shown_without_provider(&serde_json::json!({ "needs": "length", "title": "Position" }), |_| false));
    }

    #[test]
    fn the_editor_documents_every_setting() {
        let file = crate::settings::scratch("document", "{}");
        // Trash: no block yet, so every setting commented out, with its unit.
        let trash = settings_document("trash");
        assert!(trash.contains("// \"refresh\": 5,") && trash.contains("In s."), "{trash}");
        // Rail: choices listed, an example in place of a null default, and
        // descriptions wrapped to the editor's width.
        let rail = settings_document("rail");
        assert!(rail.contains("One of \"left\", \"right\", \"bottom\""), "{rail}");
        assert!(rail.contains("// \"length\": 600,"), "{rail}");
        assert!(rail.lines().all(|l| l.chars().count() <= 80), "{rail}");
        // What the editor shows saves as is, and reads back as nothing set.
        assert!(crate::settings::parse(&rail).unwrap().is_empty());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_comma_already_after_the_last_setting_isnt_doubled() {
        // A block whose last setting already has its comma, comments after
        // it, and settings missing (they're added below): one comma.
        let file = crate::settings::scratch(
            "one-comma",
            "{\n  \"rail\": {\n    // Where it sits.\n    \"position\": \"center\",\n\n    // A note.\n  }\n}\n",
        );
        let rail = settings_document("rail");
        assert!(rail.contains("\"position\": \"center\",\n") && !rail.contains(",,"), "{rail}");
        assert!(crate::settings::parse(&rail).is_ok(), "{rail}");
        let _ = std::fs::remove_file(file);
    }
}
