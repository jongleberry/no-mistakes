//! Runtime-import handling for package.json `imports` aliases.

use super::alias_targets;
use super::entry_imports::RuntimeImport;
use super::imports_map::{self, AliasTarget, ImportAliases};
use crate::codebase::ts_resolver::ImportResolver;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn include_seeds(
    dir: &Path,
    resolver: &ImportResolver<'_>,
    aliases: &ImportAliases,
    include_children: &[&str],
) -> BTreeSet<PathBuf> {
    include_children
        .iter()
        .filter(|child| child.starts_with('#'))
        .filter_map(|child| match aliases.resolve(child) {
            Some(AliasTarget::Local(target)) => {
                alias_targets::resolve_script(dir, &target, resolver).ok()
            }
            _ => None,
        })
        .collect()
}

pub(super) fn apply(
    root: &Path,
    dir: &Path,
    resolver: &ImportResolver<'_>,
    pending: &mut VecDeque<PathBuf>,
    import: &mut RuntimeImport,
    aliases: &ImportAliases,
    own_package: &str,
) -> Result<(), Box<RuleFinding>> {
    if !import.specifier.starts_with('#') {
        return Ok(());
    }
    let alias = import.specifier.clone();
    match aliases.resolve(&alias) {
        None => Ok(()),
        Some(AliasTarget::Package { package, specifier }) => {
            import.package = package;
            import.specifier = specifier;
            Ok(())
        }
        Some(AliasTarget::Local(target)) => {
            let path = alias_targets::resolve_script(dir, &target, resolver).map_err(|reason| {
                Box::new(unanalyzable(root, dir, own_package, &alias, &reason))
            })?;
            pending.push_back(path);
            Ok(())
        }
        Some(AliasTarget::Unanalyzable(reason)) => Err(Box::new(unanalyzable(
            root,
            dir,
            own_package,
            &alias,
            &reason,
        ))),
    }
}

fn unanalyzable(
    root: &Path,
    dir: &Path,
    package: &str,
    alias: &str,
    reason: &str,
) -> RuleFinding {
    imports_map::unanalyzable(root, &dir.join("package.json"), package, alias, reason)
}
