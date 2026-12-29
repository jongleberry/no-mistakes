//! Runtime-import handling for package.json `imports` aliases.

use super::alias_targets;
use super::closure::ManifestFacts;
use super::entry_imports::RuntimeImport;
use super::imports_map::{self, AliasTarget, ImportAliases};
use super::specifier::is_node_builtin;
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
                alias_targets::resolve_local(dir, &target, resolver)
                    .ok()
                    .flatten()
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
    manifest: &ManifestFacts<'_>,
    own_package: &str,
) -> Result<bool, Box<RuleFinding>> {
    if !import.specifier.starts_with('#') {
        return Ok(true);
    }
    let alias = import.specifier.clone();
    match manifest.aliases.resolve(&alias) {
        None => Ok(true),
        Some(AliasTarget::NodeBuiltin(_)) => Ok(false),
        Some(AliasTarget::Package { package, specifier }) => {
            if (is_node_builtin(&specifier) && !manifest.declared.contains(&package))
                || package == own_package
            {
                return Ok(false);
            }
            import.package = package;
            import.specifier = specifier;
            Ok(true)
        }
        Some(AliasTarget::Local(target)) => {
            match alias_targets::resolve_local(dir, &target, resolver) {
                Ok(Some(path)) => {
                    pending.push_back(path);
                    Ok(true)
                }
                Ok(None) => Ok(false),
                Err(reason) => Err(Box::new(unanalyzable(
                    root,
                    dir,
                    own_package,
                    &alias,
                    &reason,
                ))),
            }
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
