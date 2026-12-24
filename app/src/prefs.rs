//! Opening Preferences: the managr-preferences mod (mods/managr-preferences),
//! run as a tile, so it's its own app in ⌘-Tab. Managr always loads the
//! built-in copy (see `mods::PREFERENCES`).

/// The pages Preferences can be opened at (`openPreferences(page)`):
/// `"ai"`, Mods › New Mod with AI… (setup's Write a Mod with AI…).
pub const PAGES: &[&str] = &["ai"];

/// Opens Preferences, or brings the open one forward.
pub fn show() {
    if crate::pin::activate_bundle(&crate::tile::bundle_id(crate::mods::PREFERENCES)) {
        return;
    }
    crate::tile::open(crate::mods::PREFERENCES);
}

/// Where the page Preferences should show is left for it: Preferences is
/// a process of its own, which takes it when it starts or within a second.
fn page_file() -> std::path::PathBuf {
    crate::mods::support().join("preferences-page")
}

/// Opens Preferences at `page` (one of PAGES).
pub fn show_page(page: &str) {
    if PAGES.contains(&page) {
        let _ = std::fs::create_dir_all(crate::mods::support());
        if let Err(e) = crate::settings::write_atomic(&page_file(), page) {
            eprintln!("managr: can't leave Preferences its page: {e}");
        }
    }
    show();
}

/// The page Preferences was opened at, once: taken, so it's shown once.
pub fn take_page() -> Option<String> {
    let page = std::fs::read_to_string(page_file()).ok()?;
    let _ = std::fs::remove_file(page_file());
    let page = page.trim();
    PAGES.contains(&page).then(|| page.to_string())
}
