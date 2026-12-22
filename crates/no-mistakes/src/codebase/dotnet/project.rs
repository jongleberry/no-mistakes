mod symbols;
mod usings;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::project_items::item_values;
use super::{
    normalize_path, project_static::parse_with_sources, resolve_msbuild_path, DotnetConfigProject,
    DotnetProjectFacts,
};
use crate::codebase::ts_source::SourceStore;
mod evaluate;
pub(in crate::codebase::dotnet) use evaluate::evaluate_project_with_program;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(in crate::codebase::dotnet) use evaluate::msbuild_command;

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
    let project_dir = project_path.parent().unwrap_or(&root).to_path_buf();
    let mut warnings = Vec::new();
    let source = match SourceStore::read_prepared_or_open(sources, &project_path) {
        Ok(source) => source,
        Err(error) => {
            warnings.push(format!(
                "configured dotnet project `{}` at `{}` could not be read: {error}",
                config.name,
                project_path.display()
            ));
            return (None, warnings);
        }
    };
    let label = crate::codebase::ts_source::relative_slash_path(&root, &project_path);
    let evaluate = || evaluate_project_with_program(&project_path, &label, "dotnet");
    let evaluated = match sources {
        Some(store) => store.msbuild_project(&project_path, evaluate),
        None => evaluate(),
    }
    .map_err(|warning| warnings.push(warning))
    .ok();
    let mut facts = evaluated.unwrap_or_else(|| {
        parse_with_sources(&project_path, &source, all_files, inventory_set, sources)
    });
    finalize_project_facts(
        &mut facts,
        &root,
        all_files,
        config,
        &project_path,
        &project_dir,
    );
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
    if config.test {
        facts.is_test = true;
    }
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
    facts
        .compile_files
        .retain(|path| path.starts_with(root) && visible_files.contains(&normalize_path(path)));
}

pub(in crate::codebase::dotnet) fn parse_msbuild_output(
    project_path: &Path,
    name: &str,
    success: bool,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<DotnetProjectFacts, String> {
    if !success {
        return Err(format!(
            "dotnet msbuild failed for `{name}`: {}",
            failure_reason(stderr, stdout)
        ));
    }
    let stdout = String::from_utf8_lossy(stdout);
    parse_msbuild_json(project_path, &stdout)
        .ok_or_else(|| format!("dotnet msbuild output was not parseable for `{name}`"))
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
        assembly_name: property(properties, "AssemblyName").unwrap_or_default(),
        root_namespace: property(properties, "RootNamespace").unwrap_or_default(),
        is_test: property(properties, "IsTestProject")
            .is_some_and(|value| value.eq_ignore_ascii_case("true")),
        ..Default::default()
    };
    facts.defines = symbols::evaluated(properties);
    facts.compile_files = item_paths(items, "Compile", project_dir);
    facts.project_references = item_paths(items, "ProjectReference", project_dir);
    facts.package_references = usings::evaluated_package_references(properties, items);
    facts.usings = usings::evaluated_usings(items);
    facts.internals_visible_to = usings::evaluated_friends(items);
    usings::apply_import_flags(properties, project_dir, &mut facts);
    Some(facts)
}

fn property(properties: Option<&serde_json::Value>, name: &str) -> Option<String> {
    properties?
        .get(name)
        .and_then(|value| value.as_str())
        .map(str::to_string)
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

fn failure_reason(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let stdout = String::from_utf8_lossy(stdout);
    let lines = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    lines
        .clone()
        .find(|line| line.to_ascii_lowercase().contains("error"))
        .or_else(|| lines.into_iter().next())
        .unwrap_or("nonzero exit without diagnostics")
        .to_owned()
}
