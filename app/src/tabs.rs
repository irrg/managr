//! Browser tabs, read and focused through each browser's scripting
//! dictionary (JXA via osascript). macOS asks once per browser before
//! letting marmot script it.

use std::process::Command;

use serde::Deserialize;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Safari,
    Chromium,
    Dia,
}

fn kind(bundle: &str) -> Option<Kind> {
    match bundle {
        "com.apple.Safari" | "com.apple.SafariTechnologyPreview" => Some(Kind::Safari),
        "company.thebrowser.dia" => Some(Kind::Dia),
        "com.google.Chrome" | "company.thebrowser.Browser" | "com.brave.Browser" | "com.microsoft.edgemac"
        | "com.vivaldi.Vivaldi" => Some(Kind::Chromium),
        _ => None,
    }
}

pub fn is_browser(bundle: &str) -> bool {
    kind(bundle).is_some()
}

#[derive(Clone, Deserialize)]
pub struct Tab {
    #[serde(rename = "w")]
    pub window: usize,
    #[serde(rename = "t")]
    pub index: usize,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub active: bool,
}

fn jxa(script: &str) -> Result<String, String> {
    let out = Command::new("osascript").args(["-l", "JavaScript", "-e", script]).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Every tab in every window. Blocks while the browser answers; call it off
/// the main thread.
pub fn list(bundle: &str) -> Result<Vec<Tab>, String> {
    let kind = kind(bundle).ok_or("not a browser")?;
    // Each property is read for all of a window's tabs in one request; one
    // request per tab takes close to a minute for a few hundred tabs.
    let (titles, active) = match kind {
        Kind::Safari => ("w.tabs.name()", "w.currentTab.index() - 1"),
        Kind::Chromium => ("w.tabs.title()", "w.activeTabIndex() - 1"),
        Kind::Dia => ("w.tabs.title()", "w.tabs.id().indexOf(w.activeTab.id())"),
    };
    let script = format!(
        r#"const a = Application({bundle:?});
const out = [];
if (a.running()) a.windows().forEach((w, wi) => {{
  let titles, urls, active = -1;
  try {{ titles = {titles}; urls = w.tabs.url() }} catch (e) {{ return }}
  try {{ active = {active} }} catch (e) {{}}
  titles.forEach((title, ti) => out.push({{ w: wi, t: ti, title: title || "", url: urls[ti] || "", active: ti === active }}));
}});
JSON.stringify(out)"#
    );
    serde_json::from_str(&jxa(&script)?).map_err(|e| e.to_string())
}

/// Brings a tab (and its window) to the front.
pub fn focus(bundle: &str, tab: &Tab) {
    let Some(kind) = kind(bundle) else { return };
    let (w, t) = (tab.window, tab.index);
    let body = match kind {
        Kind::Safari => format!("const w = a.windows[{w}]; w.currentTab = w.tabs[{t}]; w.index = 1;"),
        Kind::Chromium => format!("const w = a.windows[{w}]; w.activeTabIndex = {t} + 1; w.index = 1;"),
        Kind::Dia => format!("a.windows[{w}].tabs[{t}].focus();"),
    };
    let script = format!("const a = Application({bundle:?}); {body} a.activate();");
    std::thread::spawn(move || {
        if let Err(e) = jxa(&script) {
            eprintln!("marmot: cannot focus tab: {e}");
        }
    });
}
