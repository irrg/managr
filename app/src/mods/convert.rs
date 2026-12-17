//! JSON to and from herdr's host values.

use super::*;

pub(super) fn host_to_json(v: &HostValue) -> serde_json::Value {
    use serde_json::Value;
    match v {
        HostValue::Null => Value::Null,
        HostValue::Bool(b) => Value::Bool(*b),
        HostValue::Number(n) => serde_json::Number::from_f64(*n).map_or(Value::Null, |n| {
            // Whole numbers stay whole in settings.json (40, not 40.0).
            if n.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e15) { Value::from(n.as_f64().unwrap() as i64) } else { Value::Number(n) }
        }),
        HostValue::Str(s) => Value::String(s.clone()),
        HostValue::Array(a) => Value::Array(a.iter().map(host_to_json).collect()),
        HostValue::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), host_to_json(v))).collect()),
    }
}

pub(super) fn json_to_host(v: &serde_json::Value) -> HostValue {
    use serde_json::Value;
    match v {
        Value::Null => HostValue::Null,
        Value::Bool(b) => HostValue::Bool(*b),
        Value::Number(n) => HostValue::Number(n.as_f64().unwrap_or(0.)),
        Value::String(s) => HostValue::Str(s.clone()),
        Value::Array(a) => HostValue::Array(a.iter().map(json_to_host).collect()),
        Value::Object(o) => HostValue::Object(o.iter().map(|(k, v)| (k.clone(), json_to_host(v))).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn whole_numbers_stay_whole() {
        assert_eq!(host_to_json(&HostValue::Number(40.0)), json!(40));
        assert_eq!(host_to_json(&HostValue::Number(-3.0)), json!(-3));
        assert_eq!(host_to_json(&HostValue::Number(0.5)), json!(0.5));
        // Not representable in JSON: null.
        assert_eq!(host_to_json(&HostValue::Number(f64::NAN)), json!(null));
        // Too big for i64 without loss: left as a float.
        assert_eq!(host_to_json(&HostValue::Number(1e16)), json!(1e16));
    }

    #[test]
    fn round_trips() {
        let v = json!({ "keep": ["a|b", "c"], "size": 40, "wide": true, "x": null, "f": 1.25 });
        assert_eq!(host_to_json(&json_to_host(&v)), v);
    }
}
