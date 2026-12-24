use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

pub const HTML_ID_ATTRIBUTE: &str = "id";

#[derive(Clone, Copy, Default)]
pub struct UniqueSelectorPolicy {
    pub test_ids: bool,
    pub html_ids: bool,
    pub aggregate: bool,
    pub configured_html_id_selector: bool,
    /// Skip recovered Exact values when judging unique test IDs.
    pub literal_test_ids_only: bool,
    /// HTML-ID effort is independent of configured test-ID effort.
    pub literal_html_ids_only: bool,
}

/// Where a string that is one of several results was evaluated.
#[derive(Clone, Debug, serde::Deserialize, Serialize)]
pub struct Origin {
    /// The helper or map behind the string.
    pub source: String,
    /// The evaluation: a place, or the arguments of a call with literals only.
    pub site: String,
}

pub struct ExactSelector<'a> {
    pub file: &'a Path,
    pub origin: Option<&'a Origin>,
    pub attribute: &'a str,
    pub value: &'a str,
    pub line: usize,
    pub recovered: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSelector {
    pub attribute: String,
    pub value: String,
    pub file: String,
    pub line: usize,
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum SelectorKind {
    Aggregate,
    TestId,
    HtmlId,
}

fn selector_kind(
    selector: &ExactSelector<'_>,
    policy: UniqueSelectorPolicy,
) -> Option<SelectorKind> {
    if policy.aggregate {
        return Some(SelectorKind::Aggregate);
    }
    if selector.attribute == HTML_ID_ATTRIBUTE {
        let enabled = policy.html_ids || (policy.test_ids && policy.configured_html_id_selector);
        return (enabled && !(policy.literal_html_ids_only && selector.recovered))
            .then_some(SelectorKind::HtmlId);
    }
    (policy.test_ids && !(policy.literal_test_ids_only && selector.recovered))
        .then_some(SelectorKind::TestId)
}

/// The occurrences of one string that another can collide with. Two evaluations
/// of one helper or map may give different strings, so they do not.
fn repeated(selectors: Vec<ExactSelector<'_>>) -> Vec<ExactSelector<'_>> {
    let source = selectors[0].origin.map(|origin| &origin.source);
    let one_source = source.is_some()
        && selectors
            .iter()
            .all(|selector| selector.origin.map(|origin| &origin.source) == source);
    if !one_source {
        return selectors;
    }
    let mut evaluations = BTreeMap::<&str, usize>::new();
    for origin in selectors.iter().filter_map(|selector| selector.origin) {
        *evaluations.entry(origin.site.as_str()).or_default() += 1;
    }
    selectors
        .into_iter()
        .filter(|selector| {
            selector
                .origin
                .is_some_and(|origin| evaluations[origin.site.as_str()] > 1)
        })
        .collect()
}

pub fn duplicate_selectors<'a>(
    selectors: impl IntoIterator<Item = ExactSelector<'a>>,
    policy: UniqueSelectorPolicy,
    report_path: impl Fn(&Path) -> String,
) -> Vec<DuplicateSelector> {
    let mut by_value = BTreeMap::<_, Vec<_>>::new();
    for selector in selectors {
        if let Some(kind) = selector_kind(&selector, policy) {
            by_value
                .entry((kind, selector.value))
                .or_default()
                .push(selector);
        }
    }

    let mut duplicates = Vec::new();
    for ((_, value), selectors) in by_value {
        if selectors.len() < 2 {
            continue;
        }
        for selector in repeated(selectors) {
            duplicates.push(DuplicateSelector {
                attribute: selector.attribute.to_owned(),
                value: value.to_owned(),
                file: report_path(selector.file),
                line: selector.line,
            });
        }
    }
    duplicates.sort_by(|a, b| {
        a.value
            .cmp(&b.value)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.attribute.cmp(&b.attribute))
    });
    duplicates
}

#[cfg(test)]
mod tests;
