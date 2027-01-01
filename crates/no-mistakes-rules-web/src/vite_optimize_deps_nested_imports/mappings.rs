//! Include-entry validation and imports-map canonicalization.

use super::alias_targets;
use super::imports_map::{self, AliasTarget};
use super::include_config::NestedInclude;
use super::manifest::PackageFacts;
use super::specifier::{is_node_builtin, package_name};
use super::RULE_ID;
use no_mistakes_core::codebase::ts_resolver::{ImportResolver, TsConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub(super) fn normalize_include_aliases(
    includes: &mut [(String, NestedInclude)],
    packages: &BTreeMap<String, PackageFacts>,
) -> Vec<RuleFinding> {
    let tsconfig = TsConfig::default();
    let resolver = ImportResolver::new(&tsconfig);
    let mut findings = Vec::new();
    for (file, entry) in includes {
        if !entry.child.starts_with('#') {
            continue;
        }
        let Some(package) = packages.get(&entry.parent) else {
            continue;
        };
        match package.import_aliases.resolve(&entry.child) {
            Some(AliasTarget::Package {
                package: target_pkg,
                specifier,
            }) => {
                if target_pkg != package.name {
                    entry.child = specifier;
                }
            }
            Some(AliasTarget::NodeBuiltin(_)) => {}
            Some(AliasTarget::Local(target)) => {
                if let Err(reason) = alias_targets::resolve_local(&package.dir, &target, &resolver)
                {
                    findings.push(unresolvable_include(file, entry, &package.name, &reason));
                }
            }
            Some(AliasTarget::Unanalyzable(reason)) => {
                findings.push(unresolvable_include(file, entry, &package.name, &reason));
            }
            None => findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: file.clone(),
                line: entry.line,
                message: format!(
                    "nested include \"{}\" uses imports alias \"{}\", but {} does not define it in package.json imports; define the alias or remove the include entry",
                    entry.text, entry.child, entry.parent
                ),
                import: Some(entry.text.clone()),
                target: Some("invalid-nested-child".to_string()),
            }),
        }
    }
    findings
}

pub(super) fn invalid_mappings(
    includes: &[(String, NestedInclude)],
    packages: &BTreeMap<String, PackageFacts>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (file, entry) in includes {
        let Some(package) = packages.get(&entry.parent) else {
            continue;
        };
        let Some(declared_name) = package_name(&entry.child) else {
            continue;
        };
        let declared = package.declared.contains(&declared_name);
        if entry.child.starts_with('#') || declared || is_node_builtin(&entry.child) {
            continue;
        }
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line: entry.line,
            message: format!(
                "nested include \"{}\" is not a declared dependency of {}; declare {} under dependencies, optionalDependencies, peerDependencies, or bundledDependencies, or remove the include entry if there is no runtime import",
                entry.text, entry.parent, declared_name
            ),
            import: Some(entry.text.clone()),
            target: Some("invalid-nested-child".to_string()),
        });
    }
    findings
}

fn unresolvable_include(
    file: &str,
    entry: &NestedInclude,
    package: &str,
    reason: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: entry.line,
        message: imports_map::unanalyzable_message(package, &entry.child, reason),
        import: Some(entry.text.clone()),
        target: Some("unanalyzable".to_string()),
    }
}
