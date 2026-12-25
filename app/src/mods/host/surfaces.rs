//! Surfaces: screens, the pointer, and windows mods open.

use super::*;

/// A key a mod of yours opens surfaces under: its own, apart from those
/// Managr's mods use (`popover`, `setup`…), so it can't replace or pose as
/// one of theirs (MAN-37).
pub(super) fn surface_key(key: &str, trusted: bool) -> String {
    if trusted { key.to_string() } else { format!("yours/{key}") }
}

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let opener = caller;
    m
        .function("screens", |_| {
            let rect = |(x, y, w, h): (f64, f64, f64, f64)| HostObject::new().field("x", x).field("y", y).field("width", w).field("height", h);
            let list: Vec<HostValue> = crate::pin::screens()
                .into_iter()
                .map(|s| HostObject::new().field("frame", rect(s.frame)).field("visible", rect(s.visible)).field("main", s.main).into())
                .collect();
            Ok(HostValue::Array(list))
        })
        .function("pointer", |_| {
            let (x, y, buttons) = crate::pin::pointer();
            Ok(HostObject::new().field("x", x).field("y", y).field("buttons", buttons as f64).into())
        })
        .function("openSurface", move |a| {
            let trusted = crate::privileged::is_trusted_now(&opener);
            let name = a.string(0)?.to_owned();
            if !exists(&name) {
                return Err(HostError::new(format!("there's no mod called {name}")));
            }
            let mut options = crate::surface::Options::default();
            if let Some(o) = a.get(1) {
                if let Some(r) = o.get("frame") {
                    let n = |k: &str| r.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("frame needs a number {k}")));
                    options.frame = Some((n("x")?, n("y")?, n("width")?, n("height")?));
                }
                if let Some(serde_json::Value::Object(p)) = o.get("props").map(host_to_json) {
                    options.props = p;
                }
                options.key = o.get("key").and_then(|k| k.as_str()).map(|k| surface_key(k, trusted));
                options.fit = match o.get("fit") {
                    Some(f) if f.as_bool() == Some(true) || f.as_str() == Some("start") => Some(crate::surface::Fit::Start),
                    Some(f) if f.as_str() == Some("end") => Some(crate::surface::Fit::End),
                    Some(f) if f.as_str() == Some("center") => Some(crate::surface::Fit::Center),
                    _ => None,
                };
            }
            options.inside_yours = !trusted;
            let id = crate::surface::next_id();
            // After the current event: a window can't open inside another's
            // handler without GPUI missing its first size.
            herdr_shell::with_current_app(|cx| cx.defer(move |cx| crate::surface::open(name, options, id, cx)));
            Ok(HostValue::Number(id as f64))
        })
        // Under either key: knowing a menu is open is harmless, and a copy
        // of yours of a built-in (Edit a Copy) opens its menus under yours.
        .function("openSurfaceKey", |a| {
            let key = a.string(0)?;
            let open = crate::surface::open_under(key).or_else(|| crate::surface::open_under(&surface_key(key, false)));
            Ok(open.map(HostValue::Str).unwrap_or(HostValue::Null))
        })
        .function("closeSurface", |a| {
            let id = a.number(0)? as u64;
            herdr_shell::with_current_app(|cx| cx.defer(move |cx| crate::surface::close(id, cx)));
            Ok(HostValue::Null)
        })
        .function("setFrame", |a| {
            let r = a.value(0)?;
            let n = |k: &str| r.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("setFrame needs a number {k}")));
            let (x, y, w, h) = (n("x")?, n("y")?, n("width")?, n("height")?);
            herdr_shell::with_current(|window, cx| {
                if let Some(native) = crate::pin::native(window) {
                    // Outside GPUI's update, or GPUI misses the new size;
                    // only while the window's still open (it may close first).
                    let handle = window.window_handle();
                    cx.spawn(async move |cx| {
                        if handle.update(cx, |_, _, _| ()).is_ok() {
                            crate::pin::set_frame_in(native, x, y, w, h);
                        }
                    })
                    .detach();
                }
            });
            Ok(HostValue::Null)
        })
        .function("surface", |a| {
            Ok(match surface(a.string(0)?) {
                Some(s) => HostObject::new()
                    .field("glass", s.glass)
                    .field("tint", s.tint as f64)
                    .field("radius", s.radius as f64)
                    .field("edge", s.edge)
                    .field("shadow", s.shadow)
                    .into(),
                None => HostValue::Null,
            })
        })
        .function("frontWindow", |a| {
            Ok(match crate::pin::front_window_of(a.number(0)? as i32) {
                Some(id) => HostValue::from(id as f64),
                None => HostValue::Null,
            })
        })
        .function("setVisible", |a| {
            let on = a.boolean(0)?;
            herdr_shell::with_current(|window, _| crate::pin::set_visible(window, on));
            Ok(HostValue::Null)
        })
        .function("ignoreMouse", |a| {
            let through = a.boolean(0)?;
            herdr_shell::with_current(|window, _| crate::pin::set_click_through(window, through));
            Ok(HostValue::Null)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mods_of_yours_open_surfaces_under_keys_of_their_own() {
        assert_eq!(surface_key("popover", true), "popover");
        assert_ne!(surface_key("popover", false), "popover");
        assert_ne!(surface_key("setup", false), "setup");
    }
}
