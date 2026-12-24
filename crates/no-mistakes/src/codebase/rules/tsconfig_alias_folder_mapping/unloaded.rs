//! A config whose `paths` may be in a package that was not read must not pass as
//! one that has no aliases.
use super::make_finding;
use crate::codebase::ts_resolver::UnloadedPackage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn findings(file: &str, unloaded: &[UnloadedPackage]) -> Vec<RuleFinding> {
    let mut seen = BTreeSet::new();
    unloaded
        .iter()
        .filter(|package| seen.insert(package.specifier.as_str()))
        .map(|package| {
            let (state, install) = if package.installed {
                (
                    "is installed but could not be loaded (see the warning)",
                    "repair the installed dependencies",
                )
            } else {
                (
                    "is not installed",
                    "install the dependencies before the check",
                )
            };
            let message = format!(
                "{file}: extends package `{}`, which {state}, so alias mappings were not \
                 checked; {install}, or set the rule's `tsconfig` option to the config that \
                 holds the `paths`",
                package.specifier
            );
            make_finding(file, 1, &message)
        })
        .collect()
}
