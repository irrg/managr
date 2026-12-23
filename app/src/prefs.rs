//! Opening Preferences: the managr-preferences mod (mods/managr-preferences),
//! run as a tile, so it's its own app in ⌘-Tab. Managr always loads the
//! built-in copy (see `mods::PREFERENCES`).

/// Opens Preferences, or brings the open one forward.
pub fn show() {
    if crate::pin::activate_bundle(&crate::tile::bundle_id(crate::mods::PREFERENCES)) {
        return;
    }
    crate::tile::open(crate::mods::PREFERENCES);
}
