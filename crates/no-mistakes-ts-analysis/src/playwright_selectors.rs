mod shared;

use serde::Serialize;
use shared::{repeated, Shared};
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

/// Whether an element gets a string that was read for it.
#[derive(
    Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, serde::Deserialize, Serialize,
)]
pub enum Certainty {
    #[default]
    Sure,
    /// One of the readable results of a call, which may give another of them.
    OneOf,
    /// The call or the name may also give something that could not be read.
    Partial,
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
    pub certainty: Certainty,
}

#[derive(PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSelector {
    pub attribute: String,
    pub value: String,
    pub file: String,
    pub line: usize,
}

#[derive(Default)]
pub struct Duplicates {
    pub definite: Vec<DuplicateSelector>,
    /// Uncertain values that another element has, or may have, too.
    pub possible: Vec<DuplicateSelector>,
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

pub fn duplicate_selectors<'a>(
    selectors: impl IntoIterator<Item = ExactSelector<'a>>,
    policy: UniqueSelectorPolicy,
    report_path: impl Fn(&Path) -> String,
) -> Duplicates {
    let mut by_value = BTreeMap::<_, Vec<_>>::new();
    for selector in selectors {
        if let Some(kind) = selector_kind(&selector, policy) {
            by_value
                .entry((kind, selector.value))
                .or_default()
                .push(selector);
        }
    }

    let mut duplicates = Duplicates::default();
    for ((_, value), selectors) in by_value {
        if selectors.len() < 2 {
            continue;
        }
        let selectors = repeated(selectors);
        let shared = Shared::of(&selectors);
        for selector in &selectors {
            let found = if shared.is_definite(selector) {
                &mut duplicates.definite
            } else if selector.certainty != Certainty::Sure {
                &mut duplicates.possible
            } else {
                // The uncertain value on the other side is the one to rewrite.
                continue;
            };
            found.push(DuplicateSelector {
                attribute: selector.attribute.to_owned(),
                value: value.to_owned(),
                file: report_path(selector.file),
                line: selector.line,
            });
        }
    }
    for found in [&mut duplicates.definite, &mut duplicates.possible] {
        found.sort_by(|a, b| {
            a.value
                .cmp(&b.value)
                .then_with(|| a.file.cmp(&b.file))
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.attribute.cmp(&b.attribute))
        });
    }
    duplicates
}

#[cfg(test)]
mod tests;
