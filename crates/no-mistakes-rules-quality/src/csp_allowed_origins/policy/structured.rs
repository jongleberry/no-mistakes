use super::text::HeaderName;
use super::value::{self, is_configuration, one_line, unwrap};
use super::{documents, CspPolicy, CspPolicySet};
use crate::csp_allowed_origins::extract::{
    has_overlapping_directives, is_static_csp_policy_string,
};
use serde_yaml::Value;
use std::path::Path;

/// Reads a file that has a parser, so a header name belongs to the value in the
/// same object and the order of the keys has no meaning. `None` for a file that
/// has to be read as text.
pub(super) fn parse_policies(path: &Path, text: &str) -> Option<CspPolicySet> {
    let mut policies = CspPolicySet::default();
    for document in &documents::parse(path, text)? {
        read(document, None, &mut policies);
    }
    Some(policies)
}

/// `header` is the closest header name around `value`.
fn read(value: &Value, header: Option<HeaderName>, policies: &mut CspPolicySet) {
    match value {
        Value::String(text) => {
            value::read(text, header, policies);
        }
        Value::Tagged(tagged) => read(&tagged.value, header, policies),
        Value::Sequence(items) => read_list(items, header, policies),
        Value::Mapping(entries) => {
            // In `{ key: name, value: policy }` the name belongs to the object.
            let named = entries
                .values()
                .filter_map(header_name)
                .reduce(|first, name| match name {
                    HeaderName::Enforced => name,
                    HeaderName::ReportOnly => first,
                });
            for (key, value) in entries {
                let field = key.as_str();
                let key = field.and_then(HeaderName::of_key);
                // Terraform references have no literal text. Only a header's
                // value slot has policy semantics, not its sibling attributes.
                if (key == Some(HeaderName::Enforced)
                    || (named == Some(HeaderName::Enforced) && field == Some("value")))
                    && contains_reference(value)
                {
                    policies.unread_value = true;
                    continue;
                }
                read(value, key.or(named).or(header), policies);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn read_list(items: &[Value], header: Option<HeaderName>, policies: &mut CspPolicySet) {
    // In `[name, value]` the name belongs to the next item.
    let mut scope = header;
    let mut enforced = Vec::new();
    for item in items {
        if let Some(name) = header_name(item) {
            scope = Some(name);
            continue;
        }
        match item.as_str() {
            Some(text)
                if scope != Some(HeaderName::ReportOnly) && !is_configuration(text, scope) =>
            {
                enforced.push(one_line(unwrap(text)).into_owned());
            }
            _ => read(item, scope, policies),
        }
        scope = header;
    }
    policies.add(parse_items(&enforced), false);
}

/// The header that a string names. A policy has spaces, and a name has none.
fn header_name(value: &Value) -> Option<HeaderName> {
    HeaderName::of_word(value.as_str()?)
}

/// The strings of one list. They are the directives of one policy when no
/// directive is there twice, as in the lists of a JS/TS policy file.
fn parse_items(items: &[String]) -> Vec<CspPolicy> {
    let one_policy = !has_overlapping_directives(items)
        && !items
            .iter()
            .any(|item| item.contains(',') && is_static_csp_policy_string(item));
    if one_policy {
        CspPolicy::parse_unnamed(&items.join("; "))
    } else {
        items
            .iter()
            .flat_map(|item| CspPolicy::parse_unnamed(item))
            .collect()
    }
}

// Conditional and composite expressions are represented as sequences.
fn contains_reference(value: &Value) -> bool {
    match value {
        Value::Tagged(tag) => tag.tag == "terraform-reference" || contains_reference(&tag.value),
        Value::Sequence(items) => items.iter().any(contains_reference),
        Value::Mapping(entries) => entries.values().any(contains_reference),
        _ => false,
    }
}
