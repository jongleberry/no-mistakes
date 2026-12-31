mod project_file_items;
mod symbols;
mod test_project;
mod usings;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::project_items::{self, item_values};
use super::{
    normalize_path, project_static::parse_with_sources, resolve_msbuild_path, DotnetConfigProject,
    DotnetProjectFacts,
};
use crate::codebase::ts_source::SourceStore;
mod evaluate;
pub(in crate::codebase::dotnet) use evaluate::evaluate_project_with_program;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(in crate::codebase::dotnet) use evaluate::msbuild_command;
pub(in crate::codebase::dotnet) use test_project::has_test_signals;

pub(super) fn build_inventory_set<'a>(
    root: &Path,
    all_files: &'a [PathBuf],
) -> crate::fx::FxHashSet<&'a Path> {
    #[cfg(any(test, feature = "test-instrumentation"))]
    super::inventory_counter::record(root);
    let _ = root;
    all_files.iter().map(PathBuf::as_path).collect()
}

pub(in crate::codebase::dotnet) fn parse_project(
    root: &Path,
    all_files: &[PathBuf],
    inventory_set: &crate::fx::FxHashSet<&Path>,
    config: &DotnetConfigProject,
    sources: Option<&SourceStore>,
) -> (Option<DotnetProjectFacts>, Vec<String>) {
    let root = normalize_path(root);
    let project_path = normalize_path(&crate::config::resolve(&root, Path::new(&config.project)));
    let dir = project_path.parent().unwrap_or(&root);
    let label = crate::codebase::ts_source::relative_slash_path(&root, &project_path);
    let mut warnings = Vec::new();
    let source = match SourceStore::read_any_encoding(sources, &project_path) {
        Ok(source) => source,
        Err(error) => {
            let reason = format!(
                "configured dotnet project `{}` at `{label}` could not be read: {error}",
                config.name,
            );
            if let Some(store) = sources {
                store.record_msbuild_error(&project_path, reason.clone());
            }
            warnings.push(reason);
            return (None, warnings);
        }
    };
    let evaluate = || evaluate_project_with_program(&project_path, &label, "dotnet");
    let evaluated = match sources {
        Some(store) => store.msbuild_project(&project_path, evaluate),
        None => evaluate(),
    };
    let sdk_unavailable = evaluated
        .as_ref()
        .err()
        .is_some_and(|reason| reason.starts_with("dotnet executable unavailable:"));
    if let Err(warning) = &evaluated {
        warnings.push(warning.clone());
    }
    let read_project_file =
        || parse_with_sources(&project_path, &source, all_files, inventory_set, sources);
    let mut facts = evaluated
        .map(|mut facts| {
            // The SDK query omits output items. Read copy declarations
            // from the project even when MSBuild succeeds.
            if !facts.without_framework {
                facts.read_copied_files(&source, all_files, inventory_set, sources);
            }
            facts
        })
        .unwrap_or_else(|_| read_project_file());
    test_project::apply_project_file(&mut facts, &source);
    // Without a framework MSBuild lists only the compile items the project
    // names, not the default ones, so add what the project file gives.
    if facts.without_framework {
        project_file_items::add(&mut facts, read_project_file());
    }
    if sdk_unavailable {
        if let Some(store) = sources {
            if let Some(error) = &facts.xml_error {
                store.record_msbuild_error(
                    &project_path,
                    format!(
                        "configured dotnet project `{}` at `{label}` has invalid MSBuild XML: {error}",
                        config.name,
                    ),
                );
            }
            for (import_path, error) in &facts.import_xml_errors {
                store.record_msbuild_import_error(import_path, &project_path, error.clone());
            }
        }
    }
    super::linked_items::project(&mut facts, inventory_set, sources);
    finalize_project_facts(&mut facts, &root, all_files, config, &project_path, dir);
    (Some(facts), warnings)
}

pub(in crate::codebase::dotnet) fn finalize_project_facts(
    facts: &mut DotnetProjectFacts,
    root: &Path,
    all_files: &[PathBuf],
    config: &DotnetConfigProject,
    project_path: &Path,
    project_dir: &Path,
) {
    facts.name = config.name.clone();
    facts.project_path = project_path.to_path_buf();
    facts.project_dir = project_dir.to_path_buf();
    facts.is_test |= config.test;
    if facts.assembly_name.is_empty() {
        facts.assembly_name = project_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(&config.name)
            .to_string();
    }
    if facts.root_namespace.is_empty() {
        facts.root_namespace = facts.assembly_name.clone();
    }
    let visible_files: BTreeSet<PathBuf> =
        all_files.iter().map(|path| normalize_path(path)).collect();
    // A deleted literal Compile include still affects its project, but cannot
    // participate in source parsing or become a test file itself.
    facts.compile_files.retain(|path| {
        let visible = visible_files.contains(&normalize_path(path));
        if !visible {
            facts.build_inputs.insert(path.clone());
        }
        visible && path.starts_with(root)
    });
    facts.build_inputs.retain(|path| path.starts_with(root));
}

pub(in crate::codebase::dotnet) fn parse_msbuild_json(
    project_path: &Path,
    output: &str,
) -> Option<DotnetProjectFacts> {
    let trimmed = output.trim();
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    let value: serde_json::Value = serde_json::from_str(&trimmed[start..=end]).ok()?;
    let properties = value.get("Properties").or_else(|| value.get("properties"));
    let items = value.get("Items").or_else(|| value.get("items"));
    let project_dir = project_path.parent().unwrap_or(Path::new("."));
    let mut facts = DotnetProjectFacts {
        project_path: project_path.to_path_buf(),
        project_dir: project_dir.to_path_buf(),
        assembly_name: project_items::property(properties, "AssemblyName").unwrap_or_default(),
        root_namespace: project_items::property(properties, "RootNamespace").unwrap_or_default(),
        ..Default::default()
    };
    facts.copy_patterns =
        super::types::CopyPattern::resource_defaults(|key| properties?.get(key)?.as_str());
    facts.defines = symbols::evaluated(properties);
    facts.compile_files = item_paths(items, "Compile", project_dir);
    facts.build_inputs = project_items::BUILD_INPUT_KINDS
        .iter()
        .copied()
        .flat_map(|kind| item_paths(items, kind, project_dir))
        .collect();
    facts.project_references = item_paths(items, "ProjectReference", project_dir);
    facts.package_references = usings::evaluated_package_references(properties, items);
    test_project::apply_evaluation(properties, &mut facts);
    facts.usings = usings::evaluated_usings(items);
    facts.internals_visible_to = usings::evaluated_friends(items);
    usings::apply_import_flags(properties, project_dir, &mut facts);
    Some(facts)
}

fn item_paths(
    items: Option<&serde_json::Value>,
    item_name: &str,
    project_dir: &Path,
) -> BTreeSet<PathBuf> {
    item_values(items, item_name)
        .into_iter()
        .filter_map(|value| {
            let raw = value
                .get("Identity")
                .or_else(|| value.get("identity"))
                .and_then(|value| value.as_str())?;
            Some(resolve_msbuild_path(project_dir, raw))
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
