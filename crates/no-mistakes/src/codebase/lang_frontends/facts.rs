use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
#[path = "module_paths.rs"]
mod module_paths;
use crate::codebase::dependencies::graph::rust_test_facts::{BuildTargetGap, UnreadInclude};
pub(crate) use module_paths::{module_from_path, rust_module_from_path};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LangFileFacts {
    pub path: PathBuf,
    pub go_types: Option<Box<super::go_interfaces::Types>>,
    pub php_names: Option<Box<SubjectSymbols>>,
    pub go_names: Option<Box<SubjectSymbols>>,
    pub package: Option<String>,
    pub module: Option<String>,
    pub imports: Vec<String>,
    pub import_lines: BTreeMap<String, u32>,
    pub resolved_imports: Vec<PathBuf>,
    /// Declarations reached by name, excluding files already in `resolved_imports`.
    pub named_imports: Vec<PathBuf>,
    pub path_modules: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub declaration_kinds: Vec<&'static str>,
    pub capture_lines: BTreeMap<String, u32>,
    pub re_exports: Vec<super::declaration_lines::ReExportAlias>,
    pub references: Vec<String>,
    pub route_diagnostics: Vec<(usize, String)>,
    pub route_parents: Vec<(PathBuf, Option<String>, usize)>,
    pub route_targets: BTreeSet<PathBuf>,
    pub route_handlers: Vec<(String, String)>,
    pub routes: Vec<super::http_evidence::NativeRouteFact>,
    pub http_calls: Vec<String>,
    pub http_call_facts: Vec<super::http_evidence::NativeHttpCallFact>,
    pub queue_enqueues: Vec<String>,
    pub queue_workers: Vec<String>,
    pub enqueue_lines: Vec<usize>,
    pub worker_lines: Vec<usize>,
    pub mods: Vec<String>,
    pub go_embeds: Vec<String>,
    /// Literal read targets, resolved against the visible inventory at graph projection.
    pub runtime_files: Vec<PathBuf>,
    /// Links traversed by resolve(), independent of the final read target.
    pub runtime_links: Vec<PathBuf>,
    pub runtime_dirs: Vec<PathBuf>,
}
pub(crate) use super::rust_members::RustMembers;
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PhpClass {
    pub name: String,
    pub parent: String,
    pub mocks: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SubjectSymbols {
    pub go_import_aliases: BTreeMap<String, BTreeSet<Option<String>>>, // None uses the package name.
    pub go_methods: BTreeSet<String>,
    pub go_fields: BTreeSet<String>,
    pub go_possible_keys: BTreeSet<String>, // Possible fields stay out of test correspondence.
    pub go_selectors: BTreeMap<String, BTreeSet<String>>,
    pub php_dispatches: BTreeSet<String>,
    pub php_imports: BTreeSet<String>,
    pub php_classes: Vec<PhpClass>,
    pub namespace: String,
    pub declarations: BTreeSet<String>,
    pub references: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KotlinSymbols {
    pub namespace: String,
    pub imports: BTreeMap<String, (String, String)>,
    pub star_imports: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    pub type_references: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LangFactMap {
    /// Visible Dart and Python declarations, keyed by source file and referenced type.
    pub resolved_references: BTreeMap<PathBuf, BTreeMap<String, BTreeSet<PathBuf>>>,
    pub reference_lines: BTreeMap<PathBuf, BTreeMap<PathBuf, BTreeMap<String, u32>>>,
    pub python_clients: BTreeMap<PathBuf, Vec<String>>,
    pub unresolved_modules: BTreeMap<PathBuf, Vec<String>>,
    pub unresolved_loads: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub template_users: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub implicit_initializers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    pub pytest: BTreeMap<PathBuf, BTreeSet<PathBuf>>, // Test, helper or `conftest.py` to the files of its fixtures.
    pub files: BTreeMap<PathBuf, LangFileFacts>,
    pub declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_module: HashMap<String, BTreeSet<PathBuf>>,
    /// Without `go.mod`, imports reach each matching folder suffix.
    pub suffix_modules: BTreeSet<String>,
    /// Vendored Go imports keyed by import path, then by the folder containing `vendor/`.
    pub vendored_modules: BTreeMap<String, BTreeMap<PathBuf, String>>,
    pub files_by_package: HashMap<String, BTreeSet<PathBuf>>,
    pub import_roots: BTreeMap<String, BTreeSet<PathBuf>>,
    pub package_roots: BTreeMap<String, PathBuf>,
    pub package_path_deps: BTreeSet<(String, String)>,
    /// Files handed to the per-file extractor, including reads that yielded no facts.
    pub scanned_files: usize,
    /// Configured files the extractor skipped because the source could not be read.
    pub unread_files: BTreeSet<PathBuf>,
    /// Literal includes outside the .rs inventory that could not supply Rust facts.
    pub include_gaps: BTreeMap<PathBuf, &'static str>,
    /// Rust build-script files or includes that could not be parsed or located.
    pub build_target_gaps: BTreeMap<PathBuf, BuildTargetGap>,
    /// Rust files without a loaded package manifest or a parsed syntax tree, and
    /// files that code in no package compiles. A shared name involving one is not
    /// judged by its package.
    pub unbound_files: BTreeSet<PathBuf>,
    /// Other packages compiling this file through a manifest target, `#[path]` or
    /// `include!`, keyed by package name with the package folder as its value.
    pub compiled_by: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    /// Rust code that compiles a file which cannot be told.
    pub unread_includes: Vec<UnreadInclude>,
    /// Other packages in each proven Rust dependency closure.
    pub crate_reach: BTreeMap<String, BTreeSet<String>>,
    pub rust_exclusions: Vec<PathBuf>,
    pub rust_origins: bool,
    pub rust_origin_traces: usize,
    pub rust_members: BTreeMap<PathBuf, RustMembers>,
}
impl LangFactMap {
    pub(crate) fn index_file(&mut self, file: LangFileFacts) {
        if let Some(package) = &file.package {
            self.files_by_package
                .entry(package.clone())
                .or_default()
                .insert(file.path.clone());
        }
        if let Some(module) = &file.module {
            let name = file.path.file_name().and_then(|name| name.to_str());
            if !name.is_some_and(|name| name.ends_with("_test.go")) {
                self.files_by_module
                    .entry(module.clone())
                    .or_default()
                    .insert(file.path.clone());
            }
        }
        for declaration in &file.declarations {
            self.declarations
                .entry(declaration.clone())
                .or_default()
                .insert(file.path.clone());
            if file.path.extension().and_then(|ext| ext.to_str()) == Some("php") {
                self.files_by_module
                    .entry(declaration.clone())
                    .or_default()
                    .insert(file.path.clone());
            }
        }
        self.files.insert(file.path.clone(), file);
    }
}
pub fn configured_roots(root: &Path, entries: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .map(|entry| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(entry.trim_end_matches('/')),
            ))
        })
        .collect()
}
pub(crate) fn index_parsed_files(mut files: Vec<LangFileFacts>) -> LangFactMap {
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut facts = LangFactMap::default();
    for file in files {
        facts.index_file(file);
    }
    facts
}

pub(crate) fn files_under(
    all_files: &[PathBuf],
    roots: &[PathBuf],
    extension: &str,
) -> Vec<PathBuf> {
    if roots.is_empty() {
        return Vec::new();
    }
    all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(extension))
        .filter(|path| roots.iter().any(|root| path.starts_with(root)))
        .cloned()
        .collect()
}

pub(crate) fn owning_package<'a>(
    path: &'a Path,
    roots: &'a [PathBuf],
    names: &'a [String],
) -> Option<String> {
    roots
        .iter()
        .zip(names.iter())
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(_, name)| name.trim_end_matches('/').to_string())
}
