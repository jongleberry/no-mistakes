//! A config whose `paths` may be in a base that was not read must not pass as
//! one that has no aliases. It is not a proven violation either, so each finding is
//! marked `unanalyzable` and follows `options.unanalyzable`.
use super::make_finding;
use no_mistakes_core::codebase::ts_resolver::{UnloadedBase, UnloadedBaseReason};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn findings(file: &str, unloaded: &[UnloadedBase]) -> Vec<RuleFinding> {
    let mut seen = BTreeSet::new();
    unloaded
        .iter()
        .filter(|base| seen.insert(base.specifier.as_str()))
        .map(|base| {
            let message = match base.reason {
                UnloadedBaseReason::PackageUnreadable => package_message(
                    file,
                    &base.specifier,
                    "is installed but could not be loaded (see the warning)",
                    "repair the installed dependencies",
                ),
                UnloadedBaseReason::PackageNotInstalled => package_message(
                    file,
                    &base.specifier,
                    "was not found in node_modules",
                    "make the package available in node_modules",
                ),
                UnloadedBaseReason::ConfigDirExtends => format!(
                    "{file}: extends base `{}`, which was skipped because TypeScript does not \
                     expand `${{configDir}}` in `extends`, so alias mappings were not checked; \
                     write the path relative to the config, such as `./base.json`",
                    base.specifier
                ),
            };
            RuleFinding {
                target: Some("unanalyzable".to_string()),
                ..make_finding(file, 1, &message)
            }
        })
        .collect()
}

fn package_message(file: &str, specifier: &str, state: &str, install: &str) -> String {
    format!(
        "{file}: extends package `{specifier}`, which {state}, so alias mappings were not \
         checked; {install}, or set the rule's `tsconfig` option to the config that \
         holds the `paths`"
    )
}
