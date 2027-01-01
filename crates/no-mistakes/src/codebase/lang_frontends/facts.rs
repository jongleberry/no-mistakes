use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
#[path = "facts_helpers.rs"]
mod facts_helpers;
#[path = "module_paths.rs"]
mod module_paths;
use crate::codebase::dependencies::graph::rust_test_facts::{BuildTargetGap, UnreadInclude};
pub use facts_helpers::configured_roots;
pub(crate) use facts_helpers::{files_under, index_parsed_files, owning_package};
pub(crate) use module_paths::{module_from_path, rust_module_from_path};
include!("facts_file.rs");
pub(crate) use super::rust_members::RustMembers;
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct PhpClass {
    pub name: String,
    pub parent: String,
    pub mocks: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct SubjectSymbols {
    pub go_import_aliases: BTreeMap<String, BTreeSet<Option<String>>>, // None uses the package name.
    pub go_tests: BTreeSet<String>,
    pub go_methods: BTreeSet<String>,
    pub go_fields: BTreeSet<String>,
    pub go_possible_keys: BTreeSet<String>, // Possible fields stay out of test correspondence.
    pub go_selectors: BTreeMap<String, BTreeSet<String>>,
    pub laravel_dispatches: BTreeSet<String>,
    pub laravel_workers: Vec<String>,
    pub laravel_events: BTreeSet<String>,
    pub messenger: BTreeMap<String, MessengerType>,
    pub unknown_dispatches: BTreeSet<usize>,
    pub unknown_handlers: BTreeSet<usize>,
    pub php_dispatches: BTreeSet<String>,
    pub php_imports: BTreeSet<String>,
    pub php_function_declarations: BTreeSet<String>,
    pub php_const_declarations: BTreeSet<String>,
    pub php_function_imports: BTreeSet<String>,
    pub php_const_imports: BTreeSet<String>,
    pub php_function_references: BTreeSet<String>,
    pub php_const_references: BTreeSet<String>,
    /// Unqualified non-imported calls/consts: `ns_qualified -> global_name` (local linking only).
    pub php_function_fallbacks: BTreeMap<String, String>,
    pub php_const_fallbacks: BTreeMap<String, String>,
    pub php_classes: Vec<PhpClass>,
    pub namespace: String,
    pub declarations: BTreeSet<String>,
    pub references: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct MessengerType {
    pub start: usize,
    pub is_trait: bool,
    pub line: usize,
    pub interfaces: Vec<String>,
    pub traits: Vec<String>,
    pub aliases: BTreeMap<String, (Option<String>, String)>,
    pub parent: Option<String>,
    pub methods: BTreeMap<String, MessengerMethod>,
    pub registrations: Vec<HandlerTarget>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct MessengerMethod {
    pub(super) parameter_defaults: Vec<String>,
    pub(super) routes: Vec<(String, super::http_routes::Mapping)>,
    pub messages: BTreeSet<String>,
    pub registrations: Vec<HandlerTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub enum HandlerTarget {
    Message(String),
    Method(String),
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KotlinSymbols {
    pub extensions: BTreeSet<(String, String)>,
    pub accesses: BTreeSet<String>,
    pub namespace: String,
    pub imports: BTreeMap<String, (String, String)>,
    pub star_imports: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    pub type_references: BTreeSet<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct LangFactMap {
    pub python_methods: super::python_method_refs::PythonMethodIndex,
    /// Visible Dart and Python declarations, keyed by source file and referenced type.
    pub resolved_references: BTreeMap<PathBuf, BTreeMap<String, BTreeSet<PathBuf>>>,
    pub reference_lines: BTreeMap<PathBuf, BTreeMap<PathBuf, BTreeMap<String, u32>>>,
    /// Method and path for warning relevance only, never additional edges.
    pub python_mount_calls: BTreeMap<PathBuf, Vec<(String, String)>>,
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
