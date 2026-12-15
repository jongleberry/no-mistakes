mod manifest;
mod resolved;
pub(crate) mod scanner;
mod source;
mod target_membership;
use target_membership::target_index;

use crate::invocation::check_timeout;
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(crate) use manifest::{
    dependency_only_manifest_change, formatting_only_manifest_change, SwiftManifestDiagnostic,
};
use manifest::{
    parse_local_package_bindings, parse_local_package_paths, parse_manifest_products,
    parse_manifest_targets,
};
pub(crate) use resolved::{diff_resolved_pins, parse_resolved_pins, SwiftResolvedDiagnostic};
use source::parse_swift_file_with_sources;

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftPackageFacts {
    pub package_root: PathBuf,
    pub local_package_paths: Vec<String>,
    pub local_package_bindings: BTreeMap<String, String>,
    pub products: BTreeMap<String, Vec<String>>,
    pub targets: BTreeMap<String, SwiftTargetFacts>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftTargetFacts {
    pub name: String,
    pub is_test: bool,
    pub dependencies: Vec<String>,
    pub local_dependencies: BTreeSet<String>,
    pub product_packages: BTreeMap<String, String>,
    pub guessed_root: bool,
    pub roots: Vec<PathBuf>,
    pub sources: Option<Vec<PathBuf>>,
    pub exclude: Vec<PathBuf>,
    pub members: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftFileFacts {
    pub path: PathBuf,
    pub target: Option<String>,
    pub is_support: bool,
    pub possible_bases: BTreeSet<String>,
    pub test_classes: BTreeSet<String>,
    pub filter_blocker: Option<&'static str>,
    pub result_names: Vec<String>,
    pub aliases: Vec<String>,
    pub imports: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub references: Vec<String>,
    pub helper_calls: Vec<String>,
    pub endpoint_paths: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftFactMap {
    pub packages: Vec<SwiftPackageFacts>,
    pub files: BTreeMap<PathBuf, SwiftFileFacts>,
    pub declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_target: HashMap<String, BTreeSet<PathBuf>>,
    pub unread_files: BTreeSet<PathBuf>,
}

pub(crate) fn collect_swift_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
) -> SwiftFactMap {
    collect_swift_facts_with_sources(root, all_files, packages, None)
}

pub(crate) fn collect_swift_facts_with_sources(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> SwiftFactMap {
    collect_projected_swift_facts(root, all_files, packages, sources, |_, _, _| {})
}

pub(crate) type SwiftOwners = HashMap<PathBuf, (String, bool)>;

pub(crate) fn collect_projected_swift_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    #[cfg(any(test, feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if packages.is_empty() {
        return SwiftFactMap::default();
    }
    let mut package_facts: Vec<SwiftPackageFacts> = packages
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter_map(|package| parse_package(root, package, sources))
        .collect();
    if package_facts.is_empty() {
        return SwiftFactMap::default();
    }
    let swift_files: Vec<PathBuf> = all_files
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter(|path| {
            path.extension().and_then(|ext| ext.to_str()) == Some("swift")
                && path.file_name().and_then(|name| name.to_str()) != Some("Package.swift")
                && package_facts
                    .iter()
                    .any(|pkg| path.starts_with(&pkg.package_root))
        })
        .cloned()
        .collect();

    let mut target_by_file = target_index(&mut package_facts, &swift_files);
    project(&mut package_facts, &swift_files, &mut target_by_file);
    let mut parsed: Vec<(PathBuf, Option<SwiftFileFacts>)> = swift_files
        .par_iter()
        .map(|path| {
            check_timeout().ok().map(|()| {
                (
                    path.clone(),
                    parse_swift_file_with_sources(path, target_by_file.get(path).cloned(), sources),
                )
            })
        })
        .while_some()
        .collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut facts = SwiftFactMap {
        packages: package_facts,
        ..Default::default()
    };
    for (path, file) in parsed.into_iter().take_while(|_| check_timeout().is_ok()) {
        let Some(file) = file else {
            facts.unread_files.insert(path);
            continue;
        };
        if let Some(target) = &file.target {
            facts
                .files_by_target
                .entry(target.clone())
                .or_default()
                .insert(file.path.clone());
        }
        for declaration in &file.declarations {
            facts
                .declarations
                .entry(declaration.clone())
                .or_default()
                .insert(file.path.clone());
        }
        facts.files.insert(file.path.clone(), file);
    }
    source::retain_shadowed_tests(&mut facts);
    facts
}

fn parse_package(
    root: &Path,
    package: &str,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<SwiftPackageFacts> {
    let package_root = RepoPath::resolve_os_path(root, package.trim_end_matches(['/', '\\']));
    let manifest = package_root.join("Package.swift");
    let source = crate::codebase::ts_source::SourceStore::read_optional(sources, &manifest)?;
    let mut targets = BTreeMap::new();
    for target in parse_manifest_targets(&source) {
        targets.insert(target.name.clone(), target);
    }
    for target in targets.values_mut() {
        for root in &mut target.roots {
            *root = package_root.join(crate::codebase::ts_resolver::normalize_path(root.as_path()));
        }
    }
    Some(SwiftPackageFacts {
        package_root,
        local_package_paths: parse_local_package_paths(&source),
        local_package_bindings: parse_local_package_bindings(&source),
        products: parse_manifest_products(&source),
        targets,
    })
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
