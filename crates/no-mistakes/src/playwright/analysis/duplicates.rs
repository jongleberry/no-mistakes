use crate::playwright::analysis::types::{DuplicateSelector, UniqueSelectorPolicy};
use crate::playwright::fsutil::relative_string;
use crate::playwright::selectors::{AppSelector, AppSelectorValue};
use no_mistakes_ts_analysis::playwright_selectors::{duplicate_selectors, ExactSelector};
use std::path::Path;

pub(crate) fn build_duplicate_selectors(
    root: &Path,
    app_selectors: &[AppSelector],
    policy: UniqueSelectorPolicy,
) -> Vec<DuplicateSelector> {
    let exact = app_selectors.iter().filter_map(|selector| {
        let AppSelectorValue::Exact(value) = &selector.value else {
            return None;
        };
        Some(ExactSelector {
            file: &selector.file,
            attribute: &selector.attribute,
            value,
            line: selector.line,
            recovered: selector.recovered,
        })
    });
    duplicate_selectors(exact, policy, |file| relative_string(root, file))
}
