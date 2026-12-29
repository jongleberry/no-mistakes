//! Package name, declared dependencies, and published-entry imports.

use super::closure;
use super::declared;
use super::entry_imports::RuntimeImport;
use super::imports_map::{self, ImportAliases};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct PackageFacts {
    pub name: String,
    pub dir: PathBuf,
    pub import_aliases: ImportAliases,
    pub declared: BTreeSet<String>,
    pub workspace: BTreeSet<String>,
    pub versioned: BTreeSet<String>,
    pub imports: Vec<RuntimeImport>,
    pub unknown: Option<RuleFinding>,
}

pub(super) fn load<'a>(
    root: &Path,
    dir: &Path,
    sources: &SourceStore,
    all_files: &[PathBuf],
    include_children: &BTreeMap<&'a str, Vec<&'a str>>,
) -> Result<PackageFacts, Box<RuleFinding>> {
    let manifest = dir.join("package.json");
    let source = read_required(root, &manifest, sources)?;
    let value: Value = serde_json::from_str(&source).map_err(|error| {
        Box::new(unanalyzable(
            root,
            &manifest,
            format!("package.json is not JSON ({error})"),
        ))
    })?;
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| Box::new(unanalyzable(root, &manifest, "package.json has no name")))?
        .to_string();
    let declared = declared::dependency_names(&value)
        .map_err(|reason| Box::new(unanalyzable(root, &manifest, reason)))?;
    let workspace = declared::workspace_dependency_names(&value);
    let versioned = declared::versioned_dependency_names(&value);
    let import_aliases = imports_map::parse(&value);
    let include_children = include_children
        .get(name.as_str())
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let manifest_facts = closure::ManifestFacts {
        value: &value,
        declared: &declared,
        aliases: &import_aliases,
        include_children,
    };
    match closure::runtime_imports(root, dir, &manifest_facts, &name, sources, all_files) {
        Ok(imports) => Ok(PackageFacts {
            name,
            dir: dir.to_path_buf(),
            import_aliases,
            declared,
            workspace,
            versioned,
            imports,
            unknown: None,
        }),
        Err(finding) => Ok(unknown_package(
            name,
            dir.to_path_buf(),
            import_aliases,
            declared,
            workspace,
            versioned,
            *finding,
        )),
    }
}

fn unknown_package(
    name: String,
    dir: PathBuf,
    import_aliases: ImportAliases,
    declared: BTreeSet<String>,
    workspace: BTreeSet<String>,
    versioned: BTreeSet<String>,
    finding: RuleFinding,
) -> PackageFacts {
    PackageFacts {
        name,
        dir,
        import_aliases,
        declared,
        workspace,
        versioned,
        imports: Vec::new(),
        unknown: Some(finding),
    }
}

fn read_required(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<Arc<str>, Box<RuleFinding>> {
    sources.read_source_path(path).map_err(|error| {
        Box::new(
            no_mistakes_core::codebase::rules::source_access::read_failure(
                root,
                path,
                super::RULE_ID,
                &error,
            ),
        )
    })
}

pub(super) fn published_entry(value: &Value) -> Option<String> {
    if let Some(exports) = value.get("exports") {
        if let Some(entry) = exports.as_str() {
            return Some(entry.to_string());
        }
        if let Some(entry) = exports.get(".").and_then(string_entry) {
            return Some(entry);
        }
        if let Some(entry) = string_entry(exports) {
            return Some(entry);
        }
    }
    for key in ["module", "main"] {
        if let Some(entry) = value.get(key).and_then(Value::as_str) {
            if !entry.is_empty() {
                return Some(entry.to_string());
            }
        }
    }
    None
}

fn string_entry(value: &Value) -> Option<String> {
    if let Some(entry) = value.as_str() {
        return (!entry.is_empty()).then(|| entry.to_string());
    }
    let object = value.as_object()?;
    for key in ["import", "default", "module", "require"] {
        if let Some(entry) = object.get(key).and_then(string_entry) {
            return Some(entry);
        }
    }
    None
}

pub(super) fn entry_path(dir: &Path, entry: &str) -> PathBuf {
    let relative = entry.strip_prefix("./").unwrap_or(entry);
    no_mistakes_core::codebase::ts_resolver::normalize_path(&dir.join(relative))
}

pub(super) fn unanalyzable(root: &Path, path: &Path, reason: impl AsRef<str>) -> RuleFinding {
    let reason = reason.as_ref();
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file: relative_slash_path(root, path),
        line: 1,
        message: format!(
            "cannot verify {}: {reason}; write a static package manifest and published entry so this check can verify nested imports",
            super::RULE_ID
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
    }
}
