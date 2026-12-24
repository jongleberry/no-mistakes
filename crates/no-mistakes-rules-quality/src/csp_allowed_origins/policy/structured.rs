use super::text::{parse_policies_from_text, HeaderName};
use super::{CspPolicy, CspPolicySet};
use crate::csp_allowed_origins::extract::{
    has_overlapping_directives, is_static_csp_policy_string,
};
use serde::Deserialize;
use serde_yaml::Value;
use std::path::Path;

/// Reads a JSON or YAML file as data, so a header name belongs to the value in
/// the same object and the order of the keys has no meaning. `None` for other
/// files and for text that does not parse, such as a template.
pub(super) fn parse_policies(path: &Path, text: &str) -> Option<CspPolicySet> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let text = text.trim_start_matches('\u{feff}');
    let documents: Vec<Value> = match extension.as_str() {
        "json" => vec![serde_json::from_str(text).ok()?],
        "yml" | "yaml" => serde_yaml::Deserializer::from_str(text)
            .map(Value::deserialize)
            .collect::<Result<_, _>>()
            .ok()?,
        _ => return None,
    };
    let mut policies = CspPolicySet::default();
    for document in &documents {
        read(document, false, &mut policies);
    }
    Some(policies)
}

/// `report_only` says whether the closest header name around `value` is
/// `Content-Security-Policy-Report-Only`, which the browser does not enforce.
fn read(value: &Value, report_only: bool, policies: &mut CspPolicySet) {
    match value {
        Value::String(text) => read_string(text, report_only, policies),
        Value::Tagged(tagged) => read(&tagged.value, report_only, policies),
        Value::Sequence(items) => {
            // In `[name, value]` the name belongs to the next item.
            let mut scope = report_only;
            let mut enforced = Vec::new();
            for item in items {
                if let Some(name) = header_name(item) {
                    scope = name == HeaderName::ReportOnly;
                    continue;
                }
                match item.as_str() {
                    Some(text) if !scope && !is_configuration(text) => {
                        enforced.push(text.to_owned());
                    }
                    _ => read(item, scope, policies),
                }
                scope = report_only;
            }
            policies.add(parse_items(&enforced), false);
        }
        Value::Mapping(entries) => {
            // In `{ key: name, value: policy }` the name belongs to the object.
            let mut names = entries.values().filter_map(header_name).peekable();
            let scope = match names.peek() {
                Some(_) => names.all(|name| name == HeaderName::ReportOnly),
                None => report_only,
            };
            for (key, value) in entries {
                let scope = header_name(key).map_or(scope, |name| name == HeaderName::ReportOnly);
                read(value, scope, policies);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The header that a string names. A policy has spaces, and a name has none.
fn header_name(value: &Value) -> Option<HeaderName> {
    let text = value.as_str()?.trim();
    (!text.contains(char::is_whitespace))
        .then(|| HeaderName::last_in(text))
        .flatten()
}

fn read_string(text: &str, report_only: bool, policies: &mut CspPolicySet) {
    if HeaderName::last_in(text).is_some() || (!report_only && is_configuration(text)) {
        policies.extend(parse_policies_from_text(text));
    } else {
        policies.add(CspPolicy::parse_list(text), report_only);
    }
}

/// Server configuration or a header line inside a string.
fn is_configuration(text: &str) -> bool {
    HeaderName::last_in(text).is_some() || text.trim().contains(['"', '\n'])
}

/// The strings of one list. They are the directives of one policy when no
/// directive is there twice, as in the lists of a JS/TS policy file.
fn parse_items(items: &[String]) -> Vec<CspPolicy> {
    let one_policy = !has_overlapping_directives(items)
        && !items
            .iter()
            .any(|item| item.contains(',') && is_static_csp_policy_string(item));
    if one_policy {
        CspPolicy::parse_list(&items.join("; "))
    } else {
        items
            .iter()
            .flat_map(|item| CspPolicy::parse_list(item))
            .collect()
    }
}
