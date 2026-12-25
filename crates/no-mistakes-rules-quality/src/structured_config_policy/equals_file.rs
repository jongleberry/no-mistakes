use super::keys::Selector;
use super::paths::contained_in_root;
use super::value_assertions::{
    on_line,
    selector::{any_groups, values_at_selector},
};
use super::{MatchMode, ValueAssertion, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::normalize_path;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use no_mistakes_rule_kernel::{paths::relative_slash_path, source_access::RuleSources};
use no_mistakes_workflow_topology::structured_value::parse_structured_value_located;
use serde_yaml::Value;
use std::path::Path;

pub(super) fn check_equals_file(
    root: &Path,
    rel: &str,
    sources: &impl RuleSources,
    value: &Value,
    assertion: &ValueAssertion,
    key_line: &dyn Fn(&ConfigPath) -> Option<usize>,
    uncertainty: &mut Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    let (Some(selector), Some(from)) = (assertion.selector(), assertion.comparison_selector())
    else {
        // Options validation requires `key` or `keyPath`.
        return Vec::new();
    };
    let (label, from_label) = (selector.label(), from.label());
    if assertion.file.is_empty() {
        return vec![finding(
            rel,
            assertion,
            format!("{rel}: equals-file assertion is missing `file`"),
        )];
    }
    let other_path = normalize_path(&no_mistakes_rule_kernel::paths::resolve(
        root,
        Path::new(&assertion.file),
    ));
    if !contained_in_root(root, &other_path) {
        return vec![finding(
            rel,
            assertion,
            format!(
                "{rel}: equals-file `{}` is outside the repository root",
                assertion.file
            ),
        )];
    }
    let other_rel = relative_slash_path(root, &other_path);
    let Some(source) =
        no_mistakes_rule_kernel::source_access::read_language_source(sources, &other_path)
    else {
        return vec![finding(
            rel,
            assertion,
            format!("{rel}: equals-file `{}` is missing", assertion.file),
        )];
    };
    let parsed = parse_structured_value_located(&other_path, &source);
    let other = match &parsed {
        Ok(other) => other,
        Err(error) if error.missing_merge_location => {
            uncertainty.push(super::merge_location_finding(root, &other_path, error));
            let Some(partial) = error.partial.as_deref() else {
                return Vec::new();
            };
            if !super::partial::selector_known(partial, from) {
                return Vec::new();
            }
            partial.value()
        }
        Err(error) => {
            return vec![finding(
                &other_rel,
                assertion,
                format!("{other_rel}: {error}"),
            )];
        }
    };
    if values_match(value, other, assertion.match_mode, selector, from) {
        return Vec::new();
    }
    let line = on_line(
        differing_key(value, other, assertion.match_mode, selector, from)
            .and_then(|key| key_line(&key)),
    );
    vec![finding(
        rel,
        assertion,
        assertion.message.clone().unwrap_or_else(|| {
            format!(
                "{rel}: config value `{label}`{line} must equal `{from_label}` from `{}`",
                assertion.file
            )
        }),
    )]
}

fn values_match(
    left: &Value,
    right: &Value,
    match_mode: MatchMode,
    selector: Selector<'_>,
    from: Selector<'_>,
) -> bool {
    let expected = values_at_selector(right, from);
    if expected.has_missing {
        return false;
    }
    if match_mode == MatchMode::Any {
        return !any_groups(left, selector).into_iter().any(|group| {
            !group.iter().any(|value| {
                expected
                    .values
                    .iter()
                    .any(|expected| expected.value == *value)
            })
        });
    }
    let actual = values_at_selector(left, selector);
    !actual.has_missing && actual.values == expected.values
}

/// The first value to change: the one that differs from its counterpart, or the first one
/// past the end of the compared values. Nothing when any entry of a list may match, when
/// either file lacks a selected value, or when a value differs and the two sides have
/// different counts: the values may no longer stand beside their counterparts.
fn differing_key(
    left: &Value,
    right: &Value,
    match_mode: MatchMode,
    selector: Selector<'_>,
    from: Selector<'_>,
) -> Option<ConfigPath> {
    let actual = values_at_selector(left, selector);
    let expected = values_at_selector(right, from);
    if match_mode == MatchMode::Any || actual.has_missing || expected.has_missing {
        return None;
    }
    let compared = expected.values.len();
    let differs = actual
        .values
        .iter()
        .zip(&expected.values)
        .position(|(actual, expected)| actual != expected);
    if differs.is_some() && actual.values.len() != compared {
        return None;
    }
    let index = differs.unwrap_or(compared);
    actual.values.into_iter().nth(index).map(|value| value.at)
}

fn finding(file: &str, assertion: &ValueAssertion, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message,
        import: None,
        target: Some(
            assertion
                .selector()
                .map(Selector::label)
                .unwrap_or_default(),
        ),
    }
}
