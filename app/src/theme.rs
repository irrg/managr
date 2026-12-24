//! Themes (decision 0036): Managr's look as tokens in three tiers, read
//! from a JSON file (comments allowed).
//!
//! - `primitive`: the raw values. Colour groups (`"gray": { "900": "#272524" }`,
//!   or one colour, `"white": "#ffffff"`), `font` (`family`), `type` (the
//!   type scale: `title`, `headline`, `body`, `label`, `footnote`,
//!   `caption`, each `{ size, weight }`), and the `radius` and `space`
//!   scales (points). Literal values only.
//! - `semantic`: what each colour is for (`ROLES`), as a colour or a
//!   reference to a primitive (`"{gray.900}"`), one for both appearances
//!   or `{ "light": …, "dark": … }`.
//! - `component`: sizes of the things mods draw (`COMPONENTS`), as numbers
//!   or references to numeric primitives (`"{space.4}"`).
//!
//! Besides the tiers, `mods`: overrides for one mod by name (decision
//! 0039): `semantic`, `component`, and the `radius`, `space` and `type`
//! scales, resolved against the theme's primitives into `Theme::mods`.
//! `theme()` gives a mod `Theme::scoped(its name)`.
//!
//! Managr's own theme, `managr`, is `app/theme/managr.json`, built in, as
//! is `loud` (`BUILT_IN`, a test theme). A
//! theme of yours is `~/.config/managr/themes/<name>.json`, picked by the
//! `theme` setting in settings.json's `managr` block, and may be partial:
//! what it leaves out is Managr's. One that can't be used (unknown keys,
//! bad colours, references to nothing) is skipped whole: Managr's own is
//! used, `<name>.error` beside the file says why (never through a linked
//! `themes/`), and Preferences shows it.
//!
//! `current()` is the theme in use, which `palette::p()` and mods'
//! `theme()` read; `poll()`, run each second in Managr and in each tile,
//! notices a changed setting or file (ui::watch_theme redraws then).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::SystemTime;

use gpui::{Hsla, Rgba};
use serde_json::{Map, Value};

use crate::palette::Palette;

/// Managr's own theme's name: the setting's default, and never a file.
pub const DEFAULT_NAME: &str = "managr";
const DEFAULT_TEXT: &str = include_str!("../theme/managr.json");

/// Every semantic role, in the order `theme()` gives them. The first ten
/// are the ones `theme()` gave before themes; none is ever dropped.
pub use crate::palette::ROLES;

/// The roles `theme()` has always given as `#rrggbb`: they stay so while
/// opaque. Every other colour is `#rrggbbaa`.
const SHORT_HEX: &[&str] = &["alert", "quiet", "onAlert"];

/// The type scale's steps.
pub const TYPE_STYLES: &[&str] = &["title", "headline", "body", "label", "footnote", "caption"];

/// Component tokens: each component and its sizes (heights are minimums).
pub const COMPONENTS: &[(&str, &[&str])] = &[
    ("line", &["width"]),
    ("focus", &["width", "gap"]),
    ("icon", &["size", "smallSize", "largeSize", "tileSize", "tileGlyph", "tileRadius"]),
    ("row", &["height", "actionHeight", "tallHeight", "radius", "paddingX", "gap"]),
    ("button", &["height", "largeHeight", "radius", "largeRadius", "paddingX", "gap"]),
    ("switch", &["width", "height", "radius", "knobWidth", "knobHeight"]),
    ("field", &["height", "radius", "paddingX"]),
    ("badge", &["height", "radius", "paddingX", "dot"]),
    ("menu", &["width", "padding", "radius"]),
    ("card", &["width", "radius", "paddingX", "paddingY"]),
    ("section", &["gap", "headingGap", "radius", "paddingY"]),
    ("tile", &["padding", "barHeight", "closeSize", "sidebarWidth", "sidebarInset", "sidebarRadius"]),
    ("rail", &["radius", "padding", "gap", "dot"]),
];

/// Themes that ship in the app besides Managr's own, by name: picked like
/// one of yours, and a file of yours by the same name takes their place.
/// `loud` is for testing: anything that still looks like Managr under it
/// isn't reading a token.
pub const BUILT_IN: &[(&str, &str)] = &[("loud", include_str!("../theme/loud.json"))];

fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|(n, _)| *n == name).map(|(_, text)| *text)
}

const TOP: &[&str] = &["description", "primitive", "semantic", "component", "mods"];
/// What a theme's `mods` block may set for one mod (decision 0039): roles,
/// component tokens, and the radius, space and type scales.
pub const SCOPED: &[&str] = &["semantic", "component", "radius", "space", "type"];
/// Primitive groups that aren't colours.
const SCALES: &[&str] = &["radius", "space"];

/// A theme, resolved: every reference followed, every value checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The name it was picked by (`managr`, or its file's name).
    pub name: String,
    pub light: Palette,
    pub dark: Palette,
    pub font: String,
    /// The type scale, radius and space scales, and component tokens, as
    /// `theme()` gives them (numbers only).
    pub type_scale: Value,
    pub radius: Value,
    pub space: Value,
    pub component: Value,
    /// The theme as each mod named in its `mods` block sees it: this one
    /// with that mod's overrides, resolved (their own `mods` empty).
    pub mods: std::collections::BTreeMap<String, Theme>,
}

impl Theme {
    pub fn palette(&self, dark: bool) -> Palette {
        if dark { self.dark } else { self.light }
    }

    /// The theme as mod `name` sees it: with its overrides, if the theme
    /// has any for it, else the theme itself. A mod is its own name
    /// wherever it's drawn: embedded, in a tile or a popover (0039).
    pub fn scoped(&self, name: &str) -> &Theme {
        self.mods.get(name).unwrap_or(self)
    }
}

/// Whether `name` can name a theme file: letters, digits, `-` and `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A colour as written in a theme: `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
pub fn parse_colour(s: &str) -> Option<Rgba> {
    let hex = s.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits: Vec<u8> = match hex.len() {
        3 | 4 => hex.chars().map(|c| c.to_digit(16).unwrap() as u8 * 17).collect(),
        6 | 8 => (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect(),
        _ => return None,
    };
    let f = |v: u8| v as f32 / 255.;
    Some(Rgba { r: f(digits[0]), g: f(digits[1]), b: f(digits[2]), a: digits.get(3).map_or(1., |&a| f(a)) })
}

/// A colour as `#rrggbb` when opaque, else `#rrggbbaa`.
pub fn css(c: Hsla) -> String {
    let full = crate::mods::hex(c);
    if full.ends_with("ff") { full[..7].to_string() } else { full }
}

/// A reference's path (`"{gray.900}"` → `gray.900`), if it is one.
fn reference(s: &str) -> Option<&str> {
    s.strip_prefix('{')?.strip_suffix('}')
}

fn is_number(v: &Value, min: f64) -> bool {
    v.as_f64().is_some_and(|n| n.is_finite() && n >= min)
}

/// What's wrong with a theme file's object as written, before it's merged
/// over Managr's: unknown keys, values of the wrong kind, bad colours.
/// References are followed later, once merged.
fn check_shape(theme: &Map<String, Value>, errors: &mut Vec<String>) {
    for (key, value) in theme {
        match key.as_str() {
            "description" if !value.is_string() => errors.push("description: has to be text".into()),
            "description" => {}
            "primitive" => check_primitives("primitive", value, errors),
            "semantic" => check_semantic("semantic", value, errors),
            "component" => check_components("component", value, errors),
            "mods" => check_mods(value, errors),
            _ => errors.push(format!("{key}: not part of a theme (it has {})", TOP.join(", "))),
        }
    }
}

fn object<'a>(at: &str, v: &'a Value, errors: &mut Vec<String>) -> Option<&'a Map<String, Value>> {
    let o = v.as_object();
    if o.is_none() {
        errors.push(format!("{at}: has to be an object {{ … }}"));
    }
    o
}

/// A theme's `mods` block: each mod's name, and its overrides (SCOPED).
/// Whether the mod is installed is check_file's warning, not an error: a
/// mod of yours may come later.
fn check_mods(v: &Value, errors: &mut Vec<String>) {
    let Some(mods) = object("mods", v, errors) else { return };
    for (name, v) in mods {
        let at = format!("mods.{name}");
        if !valid_name(name) {
            errors.push(format!("{at}: isn't a mod's name (letters, digits, - and _)"));
            continue;
        }
        let Some(over) = object(&at, v, errors) else { continue };
        for (key, v) in over {
            match key.as_str() {
                "semantic" => check_semantic(&format!("{at}.semantic"), v, errors),
                "component" => check_components(&format!("{at}.component"), v, errors),
                // The scales, checked as primitives are (literal numbers).
                "radius" | "space" | "type" => check_primitives(&at, &Value::Object(Map::from_iter([(key.clone(), v.clone())])), errors),
                _ => errors.push(format!("{at}.{key}: not something a mod's overrides have (they're {})", SCOPED.join(", "))),
            }
        }
    }
}

/// Primitive groups under `root` (`primitive`, or `mods.<name>` for a
/// mod's scales).
fn check_primitives(root: &str, v: &Value, errors: &mut Vec<String>) {
    let Some(groups) = object(root, v, errors) else { return };
    for (group, v) in groups {
        let at = format!("{root}.{group}");
        if group.is_empty() || group.contains('.') {
            errors.push(format!("{at}: a name can't be empty or have a dot in it"));
            continue;
        }
        match group.as_str() {
            "font" => {
                let Some(font) = object(&at, v, errors) else { continue };
                for (k, v) in font {
                    match k.as_str() {
                        "family" if v.as_str().is_some_and(|s| !s.trim().is_empty()) => {}
                        "family" => errors.push(format!("{at}.family: has to be a font's name")),
                        _ => errors.push(format!("{at}.{k}: not part of font (it has family)")),
                    }
                }
            }
            "type" => {
                let Some(styles) = object(&at, v, errors) else { continue };
                for (style, v) in styles {
                    let at = format!("{at}.{style}");
                    if !TYPE_STYLES.contains(&style.as_str()) {
                        errors.push(format!("{at}: not a step of the type scale (they're {})", TYPE_STYLES.join(", ")));
                        continue;
                    }
                    let Some(fields) = object(&at, v, errors) else { continue };
                    for (k, v) in fields {
                        match k.as_str() {
                            "size" if is_number(v, 1.) => {}
                            "size" => errors.push(format!("{at}.size: has to be a number of points, 1 or more")),
                            "weight" if v.as_f64().is_some_and(|w| (1. ..=1000.).contains(&w)) => {}
                            "weight" => errors.push(format!("{at}.weight: has to be a font weight, 1 to 1000 (400 regular, 600 semibold)")),
                            _ => errors.push(format!("{at}.{k}: not part of a type style (it has size, weight)")),
                        }
                    }
                }
            }
            g if SCALES.contains(&g) => {
                let Some(steps) = object(&at, v, errors) else { continue };
                for (step, v) in steps {
                    if step.is_empty() || step.contains('.') {
                        errors.push(format!("{at}.{step}: a name can't be empty or have a dot in it"));
                    } else if !is_number(v, 0.) {
                        errors.push(format!("{at}.{step}: has to be a number of points, 0 or more"));
                    }
                }
            }
            _ => match v {
                Value::String(s) => check_literal_colour(&at, s, errors),
                Value::Object(steps) => {
                    for (step, v) in steps {
                        let at = format!("{at}.{step}");
                        match v {
                            _ if step.is_empty() || step.contains('.') => errors.push(format!("{at}: a name can't be empty or have a dot in it")),
                            Value::String(s) => check_literal_colour(&at, s, errors),
                            _ => errors.push(format!("{at}: has to be a colour, such as \"#272524\"")),
                        }
                    }
                }
                _ => errors.push(format!("{at}: has to be a colour, or an object of colours")),
            },
        }
    }
}

/// A primitive colour: a literal, never a reference.
fn check_literal_colour(at: &str, s: &str, errors: &mut Vec<String>) {
    if reference(s).is_some() {
        errors.push(format!("{at}: primitives are values, not references"));
    } else if parse_colour(s).is_none() {
        errors.push(format!("{at}: {s:?} isn't a colour (#rgb, #rrggbb or #rrggbbaa)"));
    }
}

/// A role's or token's value: a reference, or a literal checked by `ok`.
fn check_value(at: &str, v: &Value, ok: impl Fn(&Value) -> bool, what: &str, errors: &mut Vec<String>) {
    match v.as_str().and_then(reference) {
        Some(path) if path.is_empty() || path.split('.').any(str::is_empty) => errors.push(format!("{at}: {v} isn't a reference such as \"{{gray.900}}\"")),
        Some(_) => {}
        None if ok(v) => {}
        None => errors.push(format!("{at}: {v} isn't {what}, or a reference such as \"{{gray.900}}\"")),
    }
}

fn check_semantic(root: &str, v: &Value, errors: &mut Vec<String>) {
    let Some(roles) = object(root, v, errors) else { return };
    let colour = |v: &Value| v.as_str().and_then(parse_colour).is_some();
    for (role, v) in roles {
        let at = format!("{root}.{role}");
        if !ROLES.contains(&role.as_str()) {
            errors.push(format!("{at}: no such role (mods/README.md, Themes, lists them)"));
            continue;
        }
        match v {
            Value::Object(sides) => {
                for (side, v) in sides {
                    match side.as_str() {
                        "light" | "dark" => check_value(&format!("{at}.{side}"), v, colour, "a colour", errors),
                        _ => errors.push(format!("{at}.{side}: a role has light and dark, nothing else")),
                    }
                }
            }
            v => check_value(&at, v, colour, "a colour", errors),
        }
    }
}

fn check_components(root: &str, v: &Value, errors: &mut Vec<String>) {
    let Some(groups) = object(root, v, errors) else { return };
    for (group, v) in groups {
        let at = format!("{root}.{group}");
        let Some((_, tokens)) = COMPONENTS.iter().find(|(g, _)| g == group) else {
            let names: Vec<&str> = COMPONENTS.iter().map(|(g, _)| *g).collect();
            errors.push(format!("{at}: no such component (they're {})", names.join(", ")));
            continue;
        };
        let Some(values) = object(&at, v, errors) else { continue };
        for (token, v) in values {
            let at = format!("{at}.{token}");
            if tokens.contains(&token.as_str()) {
                check_value(&at, v, |v| is_number(v, 0.), "a number of points", errors);
            } else {
                errors.push(format!("{at}: not one of {group}'s tokens ({})", tokens.join(", ")));
            }
        }
    }
}

/// `over` merged into `base`: objects key by key, anything else replaced.
fn merge(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => merge_map(b, o),
        (b, o) => *b = o.clone(),
    }
}

/// Managr's own theme as written, with each role as `{ light, dark }` (so a
/// theme giving only one side keeps Managr's other).
fn default_map() -> &'static Map<String, Value> {
    static MAP: OnceLock<Map<String, Value>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = crate::settings::parse(DEFAULT_TEXT).expect("app/theme/managr.json reads");
        if let Some(Value::Object(roles)) = map.get_mut("semantic") {
            for v in roles.values_mut() {
                if !v.is_object() {
                    *v = serde_json::json!({ "light": v.clone(), "dark": v.clone() });
                }
            }
        }
        map
    })
}

/// A theme file's object, checked, laid over Managr's and resolved.
pub fn resolve(name: &str, theme: &Map<String, Value>) -> Result<Theme, Vec<String>> {
    let mut errors = Vec::new();
    check_shape(theme, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut merged = default_map().clone();
    merge_map(&mut merged, theme);
    let mods = merged.remove("mods");
    let merged = Value::Object(merged);
    let mut resolved = build(name, &merged)?;
    // Each mod's view: the merged theme with its overrides laid over it,
    // so its references resolve against the theme's primitives (and its
    // own scale steps), and what it leaves out is the theme's.
    let mut errors = Vec::new();
    for (mod_name, over) in mods.as_ref().and_then(Value::as_object).into_iter().flatten() {
        let mut scoped = merged.clone();
        for (key, v) in over.as_object().into_iter().flatten() {
            // A role the theme wrote once, given one side here: the other
            // side stays the theme's.
            if key == "semantic" {
                for (role, side) in v.as_object().into_iter().flatten() {
                    let slot = &mut scoped["semantic"][role.as_str()];
                    if side.is_object() && !slot.is_object() {
                        *slot = serde_json::json!({ "light": slot.clone(), "dark": slot.clone() });
                    }
                }
            }
            let slot = match key.as_str() {
                "semantic" | "component" => &mut scoped[key.as_str()],
                _ => &mut scoped["primitive"][key.as_str()],
            };
            merge(slot, v);
        }
        match build(name, &scoped) {
            Ok(t) => {
                resolved.mods.insert(mod_name.clone(), t);
            }
            Err(e) => errors.extend(e.into_iter().map(|e| format!("mods.{mod_name}: {e}"))),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(resolved)
}

fn merge_map(base: &mut Map<String, Value>, over: &Map<String, Value>) {
    for (k, v) in over {
        match base.get_mut(k) {
            Some(slot) => merge(slot, v),
            None => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

/// Follows every reference of a merged theme (already checked).
fn build(name: &str, merged: &Value) -> Result<Theme, Vec<String>> {
    let mut errors = Vec::new();
    let primitive = &merged["primitive"];
    let lookup = |path: &str| path.split('.').try_fold(primitive, |v, part| v.as_object()?.get(part));
    let colour = |at: &str, v: &Value, errors: &mut Vec<String>| -> Hsla {
        let s = v.as_str().unwrap_or_default();
        let found = match reference(s) {
            Some(path) => match lookup(path) {
                Some(Value::String(c)) => parse_colour(c).ok_or_else(|| format!("{at}: {s} isn't a colour")),
                Some(_) => Err(format!("{at}: {s} isn't a colour, it's a group or a size")),
                None => Err(format!("{at}: {s} isn't one of the theme's primitives")),
            },
            None => parse_colour(s).ok_or_else(|| format!("{at}: {s:?} isn't a colour")),
        };
        found.map(Hsla::from).unwrap_or_else(|e| {
            errors.push(e);
            Hsla::default()
        })
    };
    let side = |dark: bool, errors: &mut Vec<String>| {
        let key = if dark { "dark" } else { "light" };
        Palette::from_roles(dark, |role| {
            let at = format!("semantic.{role}.{key}");
            match &merged["semantic"][role] {
                Value::Object(sides) => colour(&at, &sides[key], errors),
                v => colour(&format!("semantic.{role}"), v, errors),
            }
        })
    };
    let light = side(false, &mut errors);
    let dark = side(true, &mut errors);
    let mut component = Map::new();
    for (group, tokens) in COMPONENTS {
        let mut out = Map::new();
        for token in *tokens {
            let at = format!("component.{group}.{token}");
            let v = &merged["component"][group][token];
            let n = match v.as_str().and_then(reference) {
                Some(path) => match lookup(path) {
                    Some(n) if is_number(n, 0.) => Some(n.clone()),
                    Some(_) => {
                        errors.push(format!("{at}: {v} isn't a size"));
                        None
                    }
                    None => {
                        errors.push(format!("{at}: {v} isn't one of the theme's primitives"));
                        None
                    }
                },
                None => Some(v.clone()),
            };
            out.insert(token.to_string(), n.unwrap_or(Value::Null));
        }
        component.insert(group.to_string(), Value::Object(out));
    }
    if !errors.is_empty() {
        // A role written once is used by both appearances: said once.
        let mut said = std::collections::HashSet::new();
        errors.retain(|e| said.insert(e.clone()));
        return Err(errors);
    }
    Ok(Theme {
        name: name.to_string(),
        light,
        dark,
        font: primitive["font"]["family"].as_str().unwrap_or_default().to_string(),
        type_scale: primitive["type"].clone(),
        radius: primitive["radius"].clone(),
        space: primitive["space"].clone(),
        component: Value::Object(component),
        mods: Default::default(),
    })
}

/// Managr's own theme, resolved.
pub fn default_theme() -> Arc<Theme> {
    static THEME: OnceLock<Arc<Theme>> = OnceLock::new();
    // Resolved as any theme is (over itself), so its `mods` block counts.
    THEME.get_or_init(|| Arc::new(resolve(DEFAULT_NAME, &Map::new()).expect("app/theme/managr.json resolves"))).clone()
}

/// What `theme()` gives mod `mod_name`, for one appearance: the theme with
/// that mod's overrides (Theme::scoped).
pub fn for_mod(theme: &Theme, mod_name: &str, dark: bool) -> Value {
    for_mods(theme.scoped(mod_name), dark)
}

/// What `theme()` gives a mod, for one appearance: the colours, then the
/// font, type scale, radius and space scales and component tokens.
pub fn for_mods(theme: &Theme, dark: bool) -> Value {
    let p = theme.palette(dark);
    let mut o = Map::new();
    o.insert("dark".into(), dark.into());
    for role in ROLES {
        let c = p.role(role).unwrap_or_default();
        o.insert(role.to_string(), if SHORT_HEX.contains(role) { css(c) } else { crate::mods::hex(c) }.into());
    }
    o.insert("name".into(), theme.name.clone().into());
    o.insert("font".into(), theme.font.clone().into());
    o.insert("type".into(), theme.type_scale.clone());
    o.insert("radius".into(), theme.radius.clone());
    o.insert("space".into(), theme.space.clone());
    o.insert("component".into(), theme.component.clone());
    Value::Object(o)
}

/// A theme as picked: the theme to use, what's wrong (for the log and
/// Preferences), and the `.error` file to write or clear (the theme's
/// name, and why it can't be used or None).
pub struct Loaded {
    pub theme: Arc<Theme>,
    pub problem: Option<String>,
    pub report: Option<(String, Option<String>)>,
}

impl Loaded {
    fn fallback(problem: String, report: Option<(String, Option<String>)>) -> Loaded {
        Loaded { theme: default_theme(), problem: Some(problem), report }
    }
}

/// What the `theme` setting names, if it names a file of yours.
fn file_name(setting: Option<&Value>) -> Option<&str> {
    setting.and_then(Value::as_str).filter(|n| *n != DEFAULT_NAME && valid_name(n))
}

/// The theme the `theme` setting picks, from `dir` (your themes folder).
pub fn load(dir: &Path, setting: Option<&Value>) -> Loaded {
    let name = match setting {
        None | Some(Value::Null) => return Loaded { theme: default_theme(), problem: None, report: None },
        Some(Value::String(n)) if n == DEFAULT_NAME => return Loaded { theme: default_theme(), problem: None, report: None },
        Some(Value::String(n)) if valid_name(n) => n.clone(),
        Some(Value::String(n)) => return Loaded::fallback(format!("settings.json: managr.theme: {n:?} isn't a theme's name (letters, digits, - and _), so Managr uses its own"), None),
        Some(_) => return Loaded::fallback("settings.json: managr.theme has to be a theme's name, such as \"managr\", so Managr uses its own".into(), None),
    };
    let file = dir.join(format!("{name}.json"));
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        // One that ships in the app (no .error: it always resolves, a test
        // says so).
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && built_in(&name).is_some() => {
            let text = built_in(&name).unwrap_or_default();
            return match crate::settings::parse(text).map_err(|e| vec![e]).and_then(|map| resolve(&name, &map)) {
                Ok(theme) => Loaded { theme: Arc::new(theme), problem: None, report: None },
                Err(errors) => Loaded::fallback(format!("Managr's theme {name:?} can't be used: {}", errors.join("; ")), None),
            };
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded::fallback(format!("There's no theme called {name:?} (themes/{name}.json in ~/.config/managr), so Managr uses its own"), None);
        }
        Err(e) => return Loaded::fallback(format!("Theme {name:?} can't be read ({e}), so Managr uses its own"), None),
    };
    let resolved = crate::settings::parse(&text).map_err(|e| vec![e]).and_then(|map| resolve(&name, &map));
    match resolved {
        Ok(theme) => Loaded { theme: Arc::new(theme), problem: None, report: Some((name, None)) },
        Err(errors) => {
            let more = match errors.len() {
                1 => String::new(),
                n => format!(" (and {} more)", n - 1),
            };
            let problem = format!("Theme {name:?} can't be used, so Managr uses its own: {}{more}. See themes/{name}.error", errors[0]);
            Loaded::fallback(problem, Some((name, Some(errors.join("\n")))))
        }
    }
}

/// When a file last changed, as far as a poll can tell.
fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Watches one themes folder: loads the theme again when the setting or
/// its file changes, writing or clearing the file's `.error`.
pub struct Watch {
    dir: PathBuf,
    seen: Option<(Option<Value>, Option<(SystemTime, u64)>)>,
    errors: crate::mods::ErrorFiles,
}

impl Watch {
    pub fn new(dir: PathBuf) -> Watch {
        Watch { errors: crate::mods::ErrorFiles::new(dir.clone()), dir, seen: None }
    }

    /// The theme again, if the setting or its file changed since the last
    /// poll (always, the first time).
    pub fn poll(&mut self, setting: Option<Value>) -> Option<Loaded> {
        let file = file_name(setting.as_ref()).and_then(|n| stamp(&self.dir.join(format!("{n}.json"))));
        let seen = (setting, file);
        if self.seen.as_ref() == Some(&seen) {
            return None;
        }
        let loaded = load(&self.dir, seen.0.as_ref());
        // Only beside a file that's there: the folder isn't made for it,
        // and a linked one isn't written through (ErrorFiles, real_dir).
        // Clearing one that isn't there needs nothing (and says nothing
        // about a linked folder).
        if let Some((name, error)) = &loaded.report
            && (error.is_some() || std::fs::symlink_metadata(self.dir.join(format!("{name}.error"))).is_ok())
            && let Err(e) = self.errors.report(name, error.as_deref())
        {
            eprintln!("managr: {e}");
        }
        self.seen = Some(seen);
        Some(loaded)
    }
}

/// The theme in use, once picked.
static CURRENT: RwLock<Option<Arc<Theme>>> = RwLock::new(None);
/// What's wrong with the theme setting or file, if anything.
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

/// Puts a theme in use; true when it isn't the one in use already.
fn install(loaded: Loaded) -> bool {
    let mut problem = PROBLEM.lock().unwrap_or_else(|e| e.into_inner());
    if loaded.problem != *problem
        && let Some(p) = &loaded.problem
    {
        eprintln!("managr: {p}");
    }
    *problem = loaded.problem;
    let mut current = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    let changed = current.as_ref() != Some(&loaded.theme);
    *current = Some(loaded.theme);
    changed
}

#[cfg(test)]
thread_local! {
    /// A test's theme in use, for its thread only (tests run in parallel).
    pub static TEST_CURRENT: std::cell::RefCell<Option<Arc<Theme>>> = const { std::cell::RefCell::new(None) };
}

/// The theme in use: the setting's, read the first time it's asked for (a
/// test or a check gets Managr's own, never your settings).
pub fn current() -> Arc<Theme> {
    #[cfg(test)]
    if let Some(t) = TEST_CURRENT.with_borrow(|t| t.clone()) {
        return t;
    }
    if let Some(t) = CURRENT.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return t.clone();
    }
    #[cfg(test)]
    let loaded = Loaded { theme: default_theme(), problem: None, report: None };
    // `managr check` reads no settings (check.rs): Managr's own theme.
    #[cfg(not(test))]
    let loaded = match crate::mods::checking() {
        true => Loaded { theme: default_theme(), problem: None, report: None },
        false => load(&crate::paths::themes_dir(), crate::settings::get("managr", "theme").as_ref()),
    };
    let theme = loaded.theme.clone();
    install(loaded);
    theme
}

/// `managr check --theme`: puts a theme in use for the check, by name (one
/// that ships, or one of yours) or by its file's path. Reads no settings
/// and writes no `.error`. Err with why when it can't be used.
pub fn use_for_check(spec: &str) -> Result<(), String> {
    let path = Path::new(spec);
    // A file: that file, whatever it's called (load() would take a
    // built-in's name, managr or loud, for the built-in).
    if spec.ends_with(".json") {
        let text = std::fs::read_to_string(path).map_err(|e| format!("--theme: can't read {spec}: {e}"))?;
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let theme = crate::settings::parse(&text)
            .map_err(|e| vec![e])
            .and_then(|map| resolve(&name, &map))
            .map_err(|errors| format!("--theme: {spec} can't be used: {}", errors.join("; ")))?;
        install(Loaded { theme: Arc::new(theme), problem: None, report: None });
        return Ok(());
    }
    let loaded = load(&crate::paths::themes_dir(), Some(&Value::String(spec.to_string())));
    if let Some(problem) = loaded.problem {
        return Err(format!("--theme: {problem}"));
    }
    install(loaded);
    Ok(())
}

/// What's wrong with the theme you picked, for Preferences, or None.
pub fn problem() -> Option<String> {
    current();
    PROBLEM.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Looks at the setting and the theme's file again; true when the theme in
/// use changed (redraw everything then). Writes or clears the `.error`.
pub fn poll() -> bool {
    static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
    let setting = crate::settings::get("managr", "theme");
    let mut watch = WATCH.lock().unwrap_or_else(|e| e.into_inner());
    let watch = watch.get_or_insert_with(|| Watch::new(crate::paths::themes_dir()));
    match watch.poll(setting) {
        Some(loaded) => install(loaded),
        None => false,
    }
}

/// `managr check <theme.json>`: what's wrong with a theme file (errors),
/// and what may surprise (warnings).
pub fn check_file(path: &Path) -> (Vec<String>, Vec<String>) {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut warnings = Vec::new();
    let text = std::fs::read_to_string(path);
    // Managr's own file (app/theme/managr.json) is checked as itself.
    let own = text.as_deref().is_ok_and(|t| t == DEFAULT_TEXT);
    if name == DEFAULT_NAME && !own {
        warnings.push(format!("a theme of yours called {DEFAULT_NAME} isn't used: that name is Managr's own theme. Call it something else"));
    } else if !valid_name(&name) {
        warnings.push(format!("{name:?} can't be picked by the theme setting: name the file with letters, digits, - and _"));
    }
    let text = match text {
        Ok(t) => t,
        Err(e) => return (vec![format!("{}: {e}", path.display())], warnings),
    };
    let parsed = crate::settings::parse(&text);
    if let Ok(map) = &parsed {
        warnings.extend(unknown_mods(map, crate::mods::exists));
    }
    let errors = match parsed.map_err(|e| vec![e]).and_then(|map| resolve(&name, &map)) {
        Ok(_) => Vec::new(),
        Err(errors) => errors,
    };
    (errors, warnings)
}

/// A warning for each mod a theme's `mods` block names that isn't
/// installed (`exists`): not an error, since a mod of yours may come later.
fn unknown_mods(theme: &Map<String, Value>, exists: impl Fn(&str) -> bool) -> Vec<String> {
    theme
        .get("mods")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(name, _)| valid_name(name) && !exists(name))
        .map(|(name, _)| format!("mods.{name}: there's no mod called {name:?} yet, so these overrides do nothing until there is"))
        .collect()
}

/// One theme Preferences lists: its name, what its file says it is, where
/// it is (None: in the app), and it resolved (or why it can't be used).
pub struct Listed {
    pub name: String,
    pub description: Option<String>,
    /// `themes/<name>.json`, for one of yours.
    pub file: Option<String>,
    pub theme: Result<Theme, String>,
}

/// A theme's text as Managr would read it, by name: yours in `dir`, else
/// one that ships (Managr's own is always the app's).
pub fn source_text(dir: &Path, name: &str) -> Option<String> {
    if name == DEFAULT_NAME {
        return Some(DEFAULT_TEXT.to_string());
    }
    if !valid_name(name) {
        return None;
    }
    std::fs::read_to_string(dir.join(format!("{name}.json"))).ok().or_else(|| built_in(name).map(String::from))
}

/// Every theme that can be picked, for Preferences: Managr's own, those
/// that ship (unless a file of yours takes the name), then yours in `dir`
/// by name. Reads only; a linked `themes/` is read like any.
pub fn listing(dir: &Path) -> Vec<Listed> {
    let mut yours: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(String::from))
        .filter(|n| valid_name(n) && n != DEFAULT_NAME)
        .collect();
    yours.sort();
    let one = |name: &str, text: &str, file: Option<String>| {
        let parsed = crate::settings::parse(text);
        let description = parsed.as_ref().ok().and_then(|m| m.get("description")).and_then(Value::as_str).map(String::from);
        let theme = parsed.map_err(|e| vec![e]).and_then(|m| resolve(name, &m)).map_err(|e| e.join("; "));
        Listed { name: name.to_string(), description, file, theme }
    };
    let mut out = vec![Listed { name: DEFAULT_NAME.into(), description: one(DEFAULT_NAME, DEFAULT_TEXT, None).description, file: None, theme: Ok((*default_theme()).clone()) }];
    for (name, text) in BUILT_IN {
        if !yours.iter().any(|y| y == name) {
            out.push(one(name, text, None));
        }
    }
    for name in yours {
        let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap_or_default();
        out.push(one(&name, &text, Some(format!("themes/{name}.json"))));
    }
    out
}

/// A free name for a copy of theme `name` in `dir`: `<name>-copy`, then
/// `<name>-copy-2` and on, none of them there (a link counts as there).
pub fn copy_name(dir: &Path, name: &str) -> Option<String> {
    let taken = |n: &str| n == DEFAULT_NAME || std::fs::symlink_metadata(dir.join(format!("{n}.json"))).is_ok();
    let base: String = format!("{name}-copy").chars().take(56).collect();
    (1..100).map(|i| if i == 1 { base.clone() } else { format!("{base}-{i}") }).find(|n| valid_name(n) && !taken(n))
}

/// Copies theme `name` (yours, one that ships, or Managr's own) to a new
/// file in `dir`, never over one that's there and never through a link:
/// the copy's name, or why not.
pub fn duplicate(dir: &Path, name: &str) -> Result<String, String> {
    let text = source_text(dir, name).ok_or_else(|| format!("there's no theme called {name:?} to copy"))?;
    crate::paths::real_dir(dir)?;
    let copy = copy_name(dir, name).ok_or("couldn't find a free name for the copy")?;
    crate::mods::write_in(dir, &format!("{copy}.json"), &text)?;
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> Map<String, Value> {
        crate::settings::parse(text).unwrap()
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("managr-theme-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn preferences_lists_managrs_the_shipped_and_yours_and_copies_without_overwriting() {
        let dir = scratch("listing");
        std::fs::write(dir.join("ocean.json"), r##"{ "description": "Blue.", "semantic": { "accent": "#0088ff" } }"##).unwrap();
        std::fs::write(dir.join("broken.json"), r#"{ "semantic": { "fg": "blue" } }"#).unwrap();
        std::fs::write(dir.join("managr.json"), "{}").unwrap();
        std::fs::write(dir.join("bad name.json"), "{}").unwrap();
        let list = listing(&dir);
        let names: Vec<&str> = list.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["managr", "loud", "broken", "ocean"]);
        assert!(list[0].file.is_none() && list[1].file.is_none());
        assert_eq!(list[3].file.as_deref(), Some("themes/ocean.json"));
        assert_eq!(list[3].description.as_deref(), Some("Blue."));
        assert!(list[2].theme.as_ref().is_err_and(|e| e.contains("fg")));
        // A file of yours called loud takes the shipped one's place.
        std::fs::write(dir.join("loud.json"), "{}").unwrap();
        let list = listing(&dir);
        assert_eq!(list.iter().filter(|l| l.name == "loud").count(), 1);
        assert_eq!(list.iter().find(|l| l.name == "loud").unwrap().file.as_deref(), Some("themes/loud.json"));
        // Copies: the next free name, never over what's there or a link.
        assert_eq!(duplicate(&dir, "ocean").unwrap(), "ocean-copy");
        assert_eq!(std::fs::read_to_string(dir.join("ocean-copy.json")).unwrap(), std::fs::read_to_string(dir.join("ocean.json")).unwrap());
        std::os::unix::fs::symlink("/nonexistent", dir.join("ocean-copy-2.json")).unwrap();
        assert_eq!(duplicate(&dir, "ocean").unwrap(), "ocean-copy-3");
        assert_eq!(duplicate(&dir, "managr").unwrap(), "managr-copy");
        assert_eq!(std::fs::read_to_string(dir.join("managr-copy.json")).unwrap(), DEFAULT_TEXT);
        assert!(duplicate(&dir, "nope").is_err());
        // A themes folder that's a link isn't written through.
        let linked = scratch("listing-link").join("themes");
        std::os::unix::fs::symlink(&dir, &linked).unwrap();
        assert!(duplicate(&linked, "ocean").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fields theme() gave before themes, and how each is written:
    /// `#rrggbb` for alert, quiet and onAlert, `#rrggbbaa` for the rest.
    const OLD_FIELDS: &[(&str, usize)] =
        &[("rail", 9), ("column", 9), ("fg", 9), ("muted", 9), ("dim", 9), ("border", 9), ("tile", 9), ("alert", 7), ("quiet", 7), ("onAlert", 7)];

    #[test]
    fn theme_keeps_every_old_field() {
        // Their values changed on purpose with the design of 2026-12-23
        // (MAN-29); the fields and their format stay.
        for dark in [false, true] {
            let t = for_mods(&default_theme(), dark);
            assert_eq!(t["dark"], dark);
            for (k, len) in OLD_FIELDS {
                let v = t[*k].as_str().unwrap_or_else(|| panic!("{k} is gone"));
                assert!(v.starts_with('#') && v.len() == *len, "{k}: {v}");
            }
        }
    }

    #[test]
    fn the_default_is_the_designs() {
        let (light, dark) = (for_mods(&default_theme(), false), for_mods(&default_theme(), true));
        for (role, l, d) in [
            ("rail", "#edebe9ff", "#242221ff"),
            ("surface", "#f6f5f4ff", "#2c2a29ff"),
            ("raised", "#ffffffff", "#3b3937ff"),
            ("fg", "#111111ff", "#edebe9ff"),
            ("hover", "#00000012", "#ffffff14"),
            ("selected", "#00000029", "#ffffff2e"),
            ("accent", "#1a6fe0ff", "#1a6fe0ff"),
            ("focus", "#1a6fe0ff", "#4d9bffff"),
            ("danger", "#b8262cff", "#ff9d9eff"),
            ("alert", "#cf3339", "#cf3339"),
            ("quiet", "#78736c", "#78736c"),
            ("onAlert", "#ffffff", "#ffffff"),
        ] {
            assert_eq!((light[role].as_str(), dark[role].as_str()), (Some(l), Some(d)), "{role}");
        }
        // Roles that share a value, as the design says.
        for t in [&light, &dark] {
            assert_eq!(t["column"], t["surface"]);
            assert_eq!(t["tile"], t["selected"]);
        }
    }

    #[test]
    fn theme_gives_the_type_scale_and_tokens() {
        let t = for_mods(&default_theme(), true);
        assert_eq!(t["name"], "managr");
        assert_eq!(t["font"], ".SystemUIFont");
        assert_eq!(t["type"]["body"], serde_json::json!({ "size": 13, "weight": 400 }));
        assert_eq!(t["type"]["title"], serde_json::json!({ "size": 15, "weight": 600 }));
        assert_eq!(t["type"]["label"], serde_json::json!({ "size": 13, "weight": 500 }));
        assert_eq!(t["type"]["caption"], serde_json::json!({ "size": 10, "weight": 600 }));
        assert_eq!(t["radius"]["md"], 6);
        assert_eq!(t["radius"]["4xl"], 18);
        assert_eq!(t["radius"]["full"], 999);
        assert_eq!(t["space"]["4"], 8);
        assert_eq!(t["space"]["10"], 20);
        assert_eq!(t["component"]["row"], serde_json::json!({ "height": 28, "actionHeight": 36, "tallHeight": 48, "radius": 6, "paddingX": 12, "gap": 8 }));
        assert_eq!(t["component"]["menu"], serde_json::json!({ "width": 220, "padding": 4, "radius": 10 }));
        assert_eq!(t["component"]["card"]["radius"], 18);
        assert_eq!(t["component"]["tile"]["padding"], 12);
        assert_eq!(t["component"]["icon"]["tileRadius"], 6);
        for role in ROLES {
            assert!(t[role].as_str().is_some_and(|s| s.starts_with('#')), "{role}");
        }
        for (group, tokens) in COMPONENTS {
            for token in *tokens {
                assert!(t["component"][group][token].is_number(), "{group}.{token}");
            }
        }
    }

    /// The design package's file, parsed.
    fn design(file: &str) -> Map<String, Value> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/design/2026-12-23").join(file);
        map(&std::fs::read_to_string(path).unwrap())
    }

    #[test]
    fn the_loader_knows_exactly_the_designs_roles_and_tokens() {
        let d = design("managr.json");
        let mut roles: Vec<&str> = d["semantic"].as_object().unwrap().keys().map(String::as_str).collect();
        let mut known = ROLES.to_vec();
        roles.sort();
        known.sort();
        assert_eq!(roles, known, "semantic roles");
        let components = d["component"].as_object().unwrap();
        let mut groups: Vec<&str> = components.keys().map(String::as_str).collect();
        let mut known: Vec<&str> = COMPONENTS.iter().map(|(g, _)| *g).collect();
        groups.sort();
        known.sort();
        assert_eq!(groups, known, "components");
        for (group, tokens) in COMPONENTS {
            let mut have: Vec<&str> = components[*group].as_object().unwrap().keys().map(String::as_str).collect();
            let mut want = tokens.to_vec();
            have.sort();
            want.sort();
            assert_eq!(have, want, "component.{group}");
        }
        let mut styles: Vec<&str> = d["primitive"]["type"].as_object().unwrap().keys().map(String::as_str).collect();
        styles.sort();
        let mut want = TYPE_STYLES.to_vec();
        want.sort();
        assert_eq!(styles, want, "type scale");
        let mut errors = Vec::new();
        check_shape(&d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn setups_card_is_wider_in_managrs_theme_and_no_one_elses() {
        let theme = default_theme();
        for dark in [false, true] {
            assert_eq!(for_mod(&theme, "setup", dark)["component"]["card"]["width"], 348);
            assert_eq!(for_mod(&theme, "popover", dark)["component"]["card"]["width"], 276);
        }
        // A theme of yours that sets every card's width keeps setup's.
        let mine = resolve("mine", &map(r##"{ "component": { "card": { "width": 300 } } }"##)).unwrap();
        assert_eq!(for_mod(&mine, "setup", true)["component"]["card"]["width"], 348);
        assert_eq!(for_mod(&mine, "wifi", true)["component"]["card"]["width"], 300);
    }

    #[test]
    fn the_shipped_themes_are_the_designs_files() {
        // app/theme/*.json are the design package's, as written, but for
        // Managr's `mods` block: setup's 348-wide card, which components.md
        // §6 sets as a scoped card.width (the package's file has none).
        assert_eq!(default_map().get("mods"), Some(&serde_json::json!({ "setup": { "component": { "card": { "width": 348 } } } })));
        let mut shipped = default_map().clone();
        shipped.remove("mods");
        assert_eq!(shipped, {
            let mut m = design("managr.json");
            if let Some(Value::Object(roles)) = m.get_mut("semantic") {
                for v in roles.values_mut() {
                    if !v.is_object() {
                        *v = serde_json::json!({ "light": v.clone(), "dark": v.clone() });
                    }
                }
            }
            m
        });
        assert_eq!(map(built_in("loud").unwrap()), design("loud.json"));
    }

    #[test]
    fn loud_resolves_and_is_picked_like_a_file() {
        let loud = resolve("loud", &map(built_in("loud").unwrap())).unwrap();
        for dark in [false, true] {
            let t = for_mods(&loud, dark);
            assert_eq!(t["surface"], "#ff00ffff");
            assert_eq!(t["accent"], "#00ff00ff");
            assert_eq!(t["alert"], "#000000");
            assert_eq!(t["font"], "Comic Sans MS");
            assert_eq!(t["radius"]["md"], 0);
            assert_eq!(t["component"]["row"]["radius"], 0);
            assert_eq!(t["component"]["card"]["width"], 320);
            assert_eq!(t["component"]["line"]["width"], 2);
            // Partial: what it leaves out is Managr's.
            assert_eq!(t["quiet"], for_mods(&default_theme(), dark)["quiet"]);
            assert_eq!(t["selection"], for_mods(&default_theme(), dark)["selection"]);
        }
        // Picked by the setting with no file: the built-in one, no .error.
        let dir = scratch("loud");
        let l = load(&dir, Some(&"loud".into()));
        assert!(l.problem.is_none() && l.report.is_none(), "{:?}", l.problem);
        assert_eq!(*l.theme, loud);
        // A file of yours by that name takes its place.
        std::fs::write(dir.join("loud.json"), r##"{ "semantic": { "fg": "#123456" } }"##).unwrap();
        let l = load(&dir, Some(&"loud".into()));
        assert_eq!(for_mods(&l.theme, true)["fg"], "#123456ff");
        assert_eq!(for_mods(&l.theme, true)["surface"], for_mods(&default_theme(), true)["surface"]);
    }

    #[test]
    fn references_resolve_to_primitives() {
        let t = resolve("x", &map(r##"{
            "primitive": { "gray": { "900": "#000000" }, "space": { "9": 18 } },
            "semantic": { "fg": "{gray.900}", "border": { "dark": "#ff000080" } },
            "component": { "row": { "gap": "{space.9}", "height": 30 } }
        }"##)).unwrap();
        let (light, dark) = (for_mods(&t, false), for_mods(&t, true));
        assert_eq!(light["fg"], "#000000ff");
        assert_eq!(dark["fg"], "#000000ff");
        // Surface refers to gray.900 too: changing the primitive moves it.
        assert_eq!(dark["surface"], "#000000ff");
        assert_eq!(light["surface"], for_mods(&default_theme(), false)["surface"]);
        assert_eq!(dark["border"], "#ff000080");
        assert_eq!(light["border"], for_mods(&default_theme(), false)["border"]);
        assert_eq!(dark["component"]["row"], serde_json::json!({ "height": 30, "actionHeight": 36, "tallHeight": 48, "radius": 6, "paddingX": 12, "gap": 18 }));
        assert_eq!(dark["space"]["9"], 18);
    }

    #[test]
    fn a_partial_theme_falls_back_to_managrs() {
        let t = resolve("x", &map(r##"{ "semantic": { "alert": "#ff0000" } }"##)).unwrap();
        for dark in [false, true] {
            let (mine, managr) = (for_mods(&t, dark), for_mods(&default_theme(), dark));
            assert_eq!(mine["alert"], "#ff0000");
            for (k, v) in managr.as_object().unwrap() {
                if k != "alert" && k != "name" {
                    assert_eq!(&mine[k], v, "{k}");
                }
            }
        }
        assert_eq!(resolve("managr", &Map::new()).unwrap(), *default_theme());
        // One side given: the other stays Managr's, for a role written once.
        let t = resolve("x", &map(r##"{ "semantic": { "quiet": { "dark": "#222" } } }"##)).unwrap();
        assert_eq!(for_mods(&t, true)["quiet"], "#222222");
        assert_eq!(for_mods(&t, false)["quiet"], "#78736c");
    }

    #[test]
    fn broken_themes_say_what_is_wrong() {
        let wrong = |text: &str| resolve("x", &map(text)).unwrap_err().join("\n");
        assert!(wrong(r##"{ "semantic": { "fg": "{gray.1000}" } }"##).contains("semantic.fg: {gray.1000} isn't one of the theme's primitives"));
        // Said once, though both appearances use it.
        assert_eq!(resolve("x", &map(r##"{ "semantic": { "fg": "{gray.1000}" } }"##)).unwrap_err().len(), 1);
        assert!(wrong(r##"{ "semantic": { "fg": "{gray}" } }"##).contains("isn't a colour, it's a group"));
        assert!(wrong(r##"{ "semantic": { "fg": "blue" } }"##).contains("semantic.fg"));
        assert!(wrong(r##"{ "semantic": { "fg": { "dark": "#12" } } }"##).contains("semantic.fg.dark"));
        assert!(wrong(r##"{ "semantic": { "fg": { "dim": "#123" } } }"##).contains("light and dark, nothing else"));
        assert!(wrong(r##"{ "semantic": { "forground": "#123" } }"##).contains("semantic.forground: no such role"));
        assert!(wrong(r##"{ "colours": {} }"##).contains("colours: not part of a theme"));
        assert!(wrong(r##"{ "primitive": { "gray": { "50": "#xyz" } } }"##).contains("primitive.gray.50"));
        assert!(wrong(r##"{ "primitive": { "gray": { "50": "{red.500}" } } }"##).contains("primitives are values"));
        assert!(wrong(r##"{ "primitive": { "type": { "huge": { "size": 40 } } } }"##).contains("not a step of the type scale"));
        assert!(wrong(r##"{ "primitive": { "type": { "body": { "size": 0 } } } }"##).contains("primitive.type.body.size"));
        assert!(wrong(r##"{ "primitive": { "font": { "name": "Inter" } } }"##).contains("primitive.font.name"));
        assert!(wrong(r##"{ "primitive": { "radius": { "md": -1 } } }"##).contains("primitive.radius.md"));
        assert!(wrong(r##"{ "component": { "row": { "hieght": 4 } } }"##).contains("component.row.hieght: not one of row's tokens"));
        assert!(wrong(r##"{ "component": { "rows": {} } }"##).contains("component.rows: no such component"));
        assert!(wrong(r##"{ "component": { "row": { "height": "{gray.50}" } } }"##).contains("component.row.height: \"{gray.50}\" isn't a size"));
        assert!(wrong(r##"{ "component": { "row": { "height": "tall" } } }"##).contains("isn't a number of points"));
        // A group replaced by one colour leaves the default's references
        // to its steps with nothing.
        assert!(wrong(r##"{ "primitive": { "red": "#f00" } }"##).contains("semantic.alert.light: {red.600}"));
    }

    /// A theme with overrides for wifi and the rail, as in mods/README.md.
    const SCOPED_THEME: &str = r##"{
        "primitive": { "brand": { "1": "#123456" } },
        "semantic": { "fg": "#eeeeee" },
        "mods": {
            "wifi": { "component": { "row": { "height": 32 } }, "semantic": { "accent": "{teal.600}", "border": "{brand.1}" } },
            "rail": { "radius": { "lg": 0, "md": 0 }, "type": { "body": { "size": 15 } } },
            "apps": { "semantic": { "fg": { "dark": "#ff0000" } } }
        }
    }"##;

    #[test]
    fn a_mods_overrides_are_merged_over_the_theme_for_that_mod_only() {
        let t = resolve("x", &map(SCOPED_THEME)).unwrap();
        let global = for_mods(&t, true);
        let wifi = for_mod(&t, "wifi", true);
        assert_eq!(wifi["component"]["row"]["height"], 32);
        // The rest of row, and every other token, is the theme's.
        assert_eq!(wifi["component"]["row"]["paddingX"], global["component"]["row"]["paddingX"]);
        assert_eq!(wifi["component"]["card"], global["component"]["card"]);
        // The theme's own changes reach the mod too.
        assert_eq!(wifi["fg"], "#eeeeeeff");
        assert_eq!(global["component"]["row"]["height"], 28);
        assert_ne!(global["accent"], wifi["accent"]);
        // Its name, and a mod with no overrides, are the theme's.
        assert_eq!(wifi["name"], "x");
        assert_eq!(for_mod(&t, "music", true), global);
        // Scales: the step changes, and tokens built on it follow.
        let rail = for_mod(&t, "rail", false);
        assert_eq!(rail["radius"]["lg"], 0);
        assert_eq!(rail["radius"]["md"], 0);
        assert_eq!(rail["radius"]["xl"], global["radius"]["xl"]);
        assert_eq!(rail["type"]["body"], serde_json::json!({ "size": 15, "weight": 400 }));
        let md_tokens: Vec<(&str, &str)> = default_map()["component"]
            .as_object()
            .unwrap()
            .iter()
            .flat_map(|(g, v)| v.as_object().unwrap().iter().filter(|(_, r)| r.as_str() == Some("{radius.md}")).map(move |(k, _)| (g.as_str(), k.as_str())))
            .collect();
        assert!(!md_tokens.is_empty());
        for (g, k) in &md_tokens {
            assert_eq!(rail["component"][g][k], 0, "{g}.{k}");
            assert_ne!(global["component"][g][k], 0, "{g}.{k}");
        }
        // One side of a role: the other is the theme's.
        assert_eq!(for_mod(&t, "apps", true)["fg"], "#ff0000ff");
        assert_eq!(for_mod(&t, "apps", false)["fg"], "#eeeeeeff");
        // An empty block, or none, changes nothing.
        let plain = resolve("x", &map(r##"{ "mods": { "wifi": {} } }"##)).unwrap();
        assert_eq!(for_mod(&plain, "wifi", true), for_mods(&plain, true));
        assert_eq!(plain.light, default_theme().light);
        assert_eq!(plain.component, default_theme().component);
    }

    #[test]
    fn a_mods_references_resolve_against_the_themes_primitives() {
        let t = resolve("x", &map(SCOPED_THEME)).unwrap();
        let wifi = for_mod(&t, "wifi", true);
        // Managr's teal, and the theme's own brand colour.
        let teal = default_map()["primitive"]["teal"]["600"].as_str().unwrap().to_lowercase();
        assert_eq!(wifi["accent"].as_str().unwrap(), format!("{teal}ff"));
        assert_eq!(wifi["border"], "#123456ff");
        // A reference to nothing fails the theme, saying which mod.
        let e = resolve("x", &map(r##"{ "mods": { "wifi": { "semantic": { "accent": "{teal.5000}" } } } }"##)).unwrap_err();
        assert_eq!(e, vec!["mods.wifi: semantic.accent: {teal.5000} isn't one of the theme's primitives".to_string()]);
        let e = resolve("x", &map(r##"{ "mods": { "wifi": { "component": { "row": { "height": "{teal.600}" } } } } }"##)).unwrap_err();
        assert!(e[0].contains("mods.wifi: component.row.height") && e[0].contains("isn't a size"), "{e:?}");
    }

    #[test]
    fn a_mods_block_with_unknown_keys_is_refused() {
        let wrong = |text: &str| resolve("x", &map(text)).unwrap_err().join("\n");
        for (text, says) in [
            (r##"{ "mods": { "wifi": { "colours": {} } } }"##, "mods.wifi.colours: not something a mod's overrides have"),
            (r##"{ "mods": { "wifi": { "primitive": {} } } }"##, "mods.wifi.primitive: not something"),
            (r##"{ "mods": { "wifi": { "font": { "family": "Inter" } } } }"##, "mods.wifi.font: not something"),
            (r##"{ "mods": { "wifi": { "component": { "row": { "hieght": 4 } } } } }"##, "mods.wifi.component.row.hieght: not one of row's tokens"),
            (r##"{ "mods": { "wifi": { "component": { "rows": {} } } } }"##, "mods.wifi.component.rows: no such component"),
            (r##"{ "mods": { "wifi": { "semantic": { "forground": "#fff" } } } }"##, "mods.wifi.semantic.forground: no such role"),
            (r##"{ "mods": { "wifi": { "semantic": { "fg": { "dim": "#fff" } } } } }"##, "mods.wifi.semantic.fg.dim"),
            (r##"{ "mods": { "wifi": { "radius": { "lg": "{radius.md}" } } } }"##, "mods.wifi.radius.lg: has to be a number"),
            (r##"{ "mods": { "wifi": { "type": { "huge": { "size": 1 } } } } }"##, "mods.wifi.type.huge: not a step"),
            (r##"{ "mods": { "wifi": 3 } }"##, "mods.wifi: has to be an object"),
            (r##"{ "mods": { "../wifi": {} } }"##, "mods.../wifi: isn't a mod's name"),
            (r##"{ "mods": [] }"##, "mods: has to be an object"),
        ] {
            assert!(wrong(text).contains(says), "{text}: {}", wrong(text));
        }
    }

    #[test]
    fn unknown_mods_are_warnings_not_errors() {
        let m = map(r##"{ "mods": { "wifi": {}, "not-yet": { "component": { "row": { "height": 30 } } } } }"##);
        let w = unknown_mods(&m, |n| n == "wifi");
        assert_eq!(w.len(), 1);
        assert!(w[0].starts_with("mods.not-yet:"), "{w:?}");
        assert!(resolve("x", &m).is_ok());
        // A file with one checks with a warning, and passes.
        let dir = scratch("scoped-check");
        std::fs::write(dir.join("mine.json"), r##"{ "mods": { "surely-no-such-mod": { "semantic": { "fg": "#fff" } } } }"##).unwrap();
        let (errors, warnings) = check_file(&dir.join("mine.json"));
        assert!(errors.is_empty(), "{errors:?}");
        assert!(warnings.iter().any(|w| w.contains("surely-no-such-mod")), "{warnings:?}");
        std::fs::write(dir.join("bad.json"), r##"{ "mods": { "wifi": { "component": { "row": { "hieght": 1 } } } } }"##).unwrap();
        assert!(check_file(&dir.join("bad.json")).0[0].contains("mods.wifi.component.row.hieght"));
    }

    #[test]
    fn a_broken_mods_block_writes_the_themes_error() {
        let dir = scratch("scoped-error");
        std::fs::write(dir.join("ocean.json"), r##"{ "mods": { "wifi": { "semantic": { "accent": "{nope.1}" } } } }"##).unwrap();
        let l = Watch::new(dir.clone()).poll(Some("ocean".into())).unwrap();
        assert!(*l.theme == *default_theme(), "the whole theme falls back");
        assert!(std::fs::read_to_string(dir.join("ocean.error")).unwrap().contains("mods.wifi: semantic.accent: {nope.1}"));
    }

    #[test]
    fn colours_take_three_four_six_or_eight_digits() {
        assert_eq!(parse_colour("#fff"), Some(Rgba { r: 1., g: 1., b: 1., a: 1. }));
        assert_eq!(parse_colour("#0000"), Some(Rgba { r: 0., g: 0., b: 0., a: 0. }));
        assert!(parse_colour("#272524").is_some() && parse_colour("#27252480").is_some());
        for bad in ["272524", "#27252", "#ggg", "", "#", "#272524801"] {
            assert_eq!(parse_colour(bad), None, "{bad}");
        }
        assert_eq!(css(Hsla::from(parse_colour("#e5484d").unwrap())), "#e5484d");
        assert_eq!(css(Hsla::from(parse_colour("#e5484d80").unwrap())), "#e5484d80");
    }

    #[test]
    fn the_setting_picks_a_file_and_falls_back() {
        let dir = scratch("pick");
        std::fs::write(dir.join("ocean.json"), r##"{ // comments are fine
            "semantic": { "alert": "#0000ff" } }"##).unwrap();
        let alert = |l: &Loaded| for_mods(&l.theme, true)["alert"].clone();
        let l = load(&dir, Some(&"ocean".into()));
        assert_eq!((alert(&l), l.problem.is_none()), ("#0000ff".into(), true));
        for managrs in [None, Some(Value::Null), Some("managr".into())] {
            let l = load(&dir, managrs.as_ref());
            assert!(l.problem.is_none() && l.report.is_none() && *l.theme == *default_theme());
        }
        for (setting, says) in [
            (Value::from("nope"), "no theme called \"nope\""),
            (Value::from("../ocean"), "isn't a theme's name"),
            (Value::from(3), "has to be a theme's name"),
        ] {
            let l = load(&dir, Some(&setting));
            assert!(*l.theme == *default_theme() && l.problem.as_deref().is_some_and(|p| p.contains(says)), "{setting}: {:?}", l.problem);
            assert!(l.report.is_none());
        }
    }

    #[test]
    fn a_broken_file_writes_an_error_and_a_fixed_one_clears_it() {
        let dir = scratch("error");
        let file = dir.join("ocean.json");
        std::fs::write(&file, r##"{ "semantic": { "fg": "{nope.1}" } }"##).unwrap();
        let mut watch = Watch::new(dir.clone());
        let l = watch.poll(Some("ocean".into())).unwrap();
        assert!(*l.theme == *default_theme());
        assert!(l.problem.unwrap().contains("ocean.error"));
        let error = std::fs::read_to_string(dir.join("ocean.error")).unwrap();
        assert!(error.contains("semantic.fg: {nope.1}"), "{error}");
        // Unchanged: nothing to load again.
        assert!(watch.poll(Some("ocean".into())).is_none());
        std::fs::write(&file, r##"{ "semantic": { "fg": "#00ff00" } }"##).unwrap();
        let l = watch.poll(Some("ocean".into())).unwrap();
        assert_eq!(for_mods(&l.theme, false)["fg"], "#00ff00ff");
        assert!(!dir.join("ocean.error").exists());
        // Broken JSON too.
        std::fs::write(&file, "{ \"semantic\": ").unwrap();
        let l = watch.poll(Some("ocean".into())).unwrap();
        assert!(l.problem.is_some() && dir.join("ocean.error").is_file());
    }

    #[test]
    fn a_linked_themes_folder_is_read_but_never_written_through() {
        let root = scratch("link");
        let real = root.join("elsewhere");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("ocean.json"), r##"{ "semantic": { "fg": 7 } }"##).unwrap();
        let linked = root.join("themes");
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        let l = Watch::new(linked.clone()).poll(Some("ocean".into())).unwrap();
        assert!(l.problem.is_some());
        assert!(!real.join("ocean.error").exists(), "wrote through the link");
        // A good one is read through the link.
        std::fs::write(real.join("ocean.json"), r##"{ "semantic": { "fg": "#010203" } }"##).unwrap();
        let l = Watch::new(linked).poll(Some("ocean".into())).unwrap();
        assert_eq!(for_mods(&l.theme, true)["fg"], "#010203ff");
        // A link named like the .error file is replaced, not followed.
        let dir = scratch("link-error");
        let target = root.join("target.txt");
        std::fs::write(&target, "mine").unwrap();
        std::os::unix::fs::symlink(&target, dir.join("ocean.error")).unwrap();
        std::fs::write(dir.join("ocean.json"), r##"{ "nope": 1 }"##).unwrap();
        Watch::new(dir.clone()).poll(Some("ocean".into())).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "mine");
        assert!(!std::fs::symlink_metadata(dir.join("ocean.error")).unwrap().file_type().is_symlink());
    }

    #[test]
    fn switching_the_setting_switches_the_theme_live() {
        let dir = scratch("switch");
        std::fs::write(dir.join("a.json"), r##"{ "semantic": { "fg": "#aa0000" } }"##).unwrap();
        std::fs::write(dir.join("b.json"), r##"{ "semantic": { "fg": "#00bb00" } }"##).unwrap();
        let mut watch = Watch::new(dir.clone());
        let fg = |l: Option<Loaded>| for_mods(&l.expect("loaded again").theme, true)["fg"].clone();
        assert_eq!(fg(watch.poll(Some("a".into()))), "#aa0000ff");
        assert_eq!(fg(watch.poll(Some("b".into()))), "#00bb00ff");
        assert_eq!(fg(watch.poll(None)), for_mods(&default_theme(), true)["fg"]);
        // An edit to the file in use (a new size, so the stamp changes
        // within the same second).
        assert!(watch.poll(Some("b".into())).is_some());
        std::fs::write(dir.join("b.json"), r##"{ "semantic": { "fg": "#0000cc" } }   "##).unwrap();
        assert_eq!(fg(watch.poll(Some("b".into()))), "#0000ccff");
    }

    #[test]
    fn check_file_reports_errors_and_warnings() {
        let dir = scratch("check");
        std::fs::write(dir.join("good.json"), r##"{ "semantic": { "fg": "#fff" } }"##).unwrap();
        std::fs::write(dir.join("bad.json"), r##"{ "semantic": { "fg": "{x.y}" }, "extra": 1 }"##).unwrap();
        std::fs::write(dir.join("managr.json"), "{}").unwrap();
        assert_eq!(check_file(&dir.join("good.json")), (vec![], vec![]));
        let (errors, _) = check_file(&dir.join("bad.json"));
        assert!(errors.iter().any(|e| e.contains("extra")), "{errors:?}");
        let (errors, warnings) = check_file(&dir.join("managr.json"));
        assert!(errors.is_empty() && warnings[0].contains("Managr's own"));
        assert!(!check_file(&dir.join("missing.json")).0.is_empty());
        // Managr's own file, and the built-in loud, check clean.
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("theme");
        assert_eq!(check_file(&own.join("managr.json")), (vec![], vec![]));
        assert_eq!(check_file(&own.join("loud.json")), (vec![], vec![]));
    }

    #[test]
    fn the_shipped_theme_needs_nothing_from_a_fallback() {
        // Every role, type step and token is in managr.json itself.
        let m = default_map();
        for role in ROLES {
            assert!(m["semantic"].get(*role).is_some(), "{role}");
        }
        for style in TYPE_STYLES {
            assert!(m["primitive"]["type"].get(*style).is_some(), "{style}");
        }
        for (group, tokens) in COMPONENTS {
            for token in *tokens {
                assert!(m["component"][group].get(*token).is_some(), "{group}.{token}");
            }
        }
        let mut errors = Vec::new();
        check_shape(m, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn the_harness_theme_is_the_default() {
        // test/fixtures/theme.json is what mods' theme() gives with
        // Managr's theme, for the Node harness (`defaultTheme()`). Write it
        // again with MANAGR_WRITE_THEME_FIXTURE=1 cargo test.
        let want = serde_json::json!({ "light": for_mods(&default_theme(), false), "dark": for_mods(&default_theme(), true) });
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test/fixtures/theme.json");
        if std::env::var_os("MANAGR_WRITE_THEME_FIXTURE").is_some() {
            std::fs::write(&path, serde_json::to_string_pretty(&want).unwrap() + "\n").unwrap();
        }
        let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("test/fixtures/theme.json")).unwrap();
        assert_eq!(have, want, "test/fixtures/theme.json is out of date: MANAGR_WRITE_THEME_FIXTURE=1 cargo test");
    }

    #[test]
    fn the_harness_scoped_theme_is_what_mods_get() {
        // test/fixtures/theme-scoped.json is what theme() gives
        // theme-reader and theme-sibling under test/fixtures/scoped-theme.json,
        // for the Node harness (`scopedTheme()`). Written again with
        // MANAGR_WRITE_THEME_FIXTURE=1 cargo test.
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test/fixtures");
        let theme = resolve("scoped-theme", &map(&std::fs::read_to_string(fixtures.join("scoped-theme.json")).unwrap())).unwrap();
        let mut want = Map::new();
        for name in ["theme-reader", "theme-sibling"] {
            want.insert(name.into(), serde_json::json!({ "light": for_mod(&theme, name, false), "dark": for_mod(&theme, name, true) }));
        }
        let want = Value::Object(want);
        let path = fixtures.join("theme-scoped.json");
        if std::env::var_os("MANAGR_WRITE_THEME_FIXTURE").is_some() {
            std::fs::write(&path, serde_json::to_string_pretty(&want).unwrap() + "\n").unwrap();
        }
        let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("test/fixtures/theme-scoped.json")).unwrap();
        assert_eq!(have, want, "test/fixtures/theme-scoped.json is out of date: MANAGR_WRITE_THEME_FIXTURE=1 cargo test");
    }

    #[test]
    fn the_readme_example_theme_checks() {
        // mods/README.md, "Themes": its example is a theme that passes.
        let readme = include_str!("../../mods/README.md");
        let section = readme.split("## 6b. Themes").nth(1).and_then(|s| s.split("\n## 7.").next()).expect("a Themes section");
        let complete = section.split("A complete theme").nth(1).expect("a complete theme");
        let example = complete.split("```json").nth(1).and_then(|s| s.split("```").next()).expect("an example");
        resolve("example", &map(example)).unwrap();
        // And its example of one mod's own look.
        let scoped = section.split("### One mod's own look").nth(1).and_then(|s| s.split("```json").nth(1)).and_then(|s| s.split("```").next()).expect("a scoped example");
        let t = resolve("example", &map(scoped)).unwrap();
        assert_eq!(for_mod(&t, "wifi", true)["component"]["row"]["height"], 32);
        assert_eq!(for_mod(&t, "rail", true)["radius"]["lg"], 0);
        for role in ROLES {
            assert!(section.contains(&format!("`{role}`")), "README's Themes doesn't list {role}");
        }
        for (group, tokens) in COMPONENTS {
            for token in *tokens {
                assert!(section.contains(&format!("`{group}.{token}`")), "README's Themes doesn't list {group}.{token}");
            }
        }
    }
}
