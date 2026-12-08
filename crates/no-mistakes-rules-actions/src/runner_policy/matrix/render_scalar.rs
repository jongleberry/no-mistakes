use crate::runner_policy::workflow_yaml::is_literal_merge_like_key;
use serde_yaml::Value;
use std::borrow::Cow;

pub fn scalar_string(value: &Value) -> Option<Cow<'_, str>> {
    const LIMIT: u64 = 1_000_000_000_000_000;
    match value {
        Value::String(s) => Some(Cow::Borrowed(s)),
        Value::Tagged(_) if is_literal_merge_like_key(value) => Some(Cow::Borrowed("<<")),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.into()),
        Value::Null => Some("".into()),
        Value::Number(n) if n.is_i64() => n
            .as_i64()
            .filter(|i| i.unsigned_abs() < LIMIT)
            .map(|i| i.to_string().into()),
        Value::Number(n) => {
            let f = n.as_f64().filter(|f| f.is_finite())?;
            if f == 0.0 {
                Some(if f.is_sign_negative() { "-0" } else { "0" }.into())
            } else if f.fract() == 0.0 && f.abs() < 1e15 {
                Some(format!("{f:.0}").into())
            } else if (1e-4..1e15).contains(&f.abs()) {
                let s = format!("{f}");
                let d = s
                    .trim_start_matches(['-', '0', '.'])
                    .bytes()
                    .filter(u8::is_ascii_digit)
                    .count();
                (!s.contains(['e', 'E']) && d <= 14).then_some(s.into())
            } else {
                None
            }
        }
        _ => None,
    }
}
