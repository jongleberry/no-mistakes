use crate::config::analysis_policy::legacy::always_reports_unresolved_sql;
use serde::de::Error;

pub(super) fn unknown_field(rule: &str, key: &str, fields: &[&'static str]) -> serde_yaml::Error {
    let mut expected = fields.to_vec();
    expected.retain(|field| !matches!(*field, "effort" | "unanalyzable"));
    expected.push("effort");
    if !always_reports_unresolved_sql(rule) {
        expected.push("unanalyzable");
    }
    serde_yaml::Error::custom(format!("unknown field `{key}`, {}", expectation(&expected)))
}

fn expectation(fields: &[&str]) -> String {
    if let [only] = fields {
        format!("expected `{only}`")
    } else if let [first, second] = fields {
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
