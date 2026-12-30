use serde::de::Error;

pub(super) fn unknown_field(key: &str, fields: &[&'static str]) -> serde_yaml::Error {
    let mut expected = fields.to_vec();
    expected.extend(["effort", "unanalyzable"]);
    serde_yaml::Error::custom(format!("unknown field `{key}`, {}", expectation(&expected)))
}

fn expectation(fields: &[&str]) -> String {
    debug_assert!(fields.len() >= 2);
    if let [first, second] = fields {
        format!("expected `{first}` or `{second}`")
    } else {
        format!(
            "expected one of {}",
            fields
                .iter()
                .map(|field| format!("`{field}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}
