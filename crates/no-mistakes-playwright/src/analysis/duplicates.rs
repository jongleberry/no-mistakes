use crate::analysis::types::UniqueSelectorPolicy;
use crate::facts::paths::relative_string;
use crate::selectors::{AppSelector, AppSelectorValue};
use no_mistakes_ts_analysis::playwright_selectors::{
    duplicate_selectors, Duplicates, ExactSelector,
};
use std::path::Path;

pub fn build_duplicate_selectors(
    root: &Path,
    app_selectors: &[AppSelector],
    policy: UniqueSelectorPolicy,
) -> Duplicates {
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
            origin: selector.origin.as_ref(),
            certainty: selector.certainty,
        })
    });
    duplicate_selectors(exact, policy, |file| relative_string(root, file))
}
