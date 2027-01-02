use dashmap::DashMap;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct DotnetConfigProject {
    pub name: String,
    pub project: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub test: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DotnetSolutionDiagnostic {
    pub path: PathBuf,
    pub message: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DotnetConfiguredProjects {
    pub projects: Vec<DotnetConfigProject>,
    pub solution_errors: Vec<DotnetSolutionDiagnostic>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DirectoryBuildPath {
    #[default]
    Auto,
    Explicit(PathBuf),
    Unresolved(String),
}

#[derive(Debug, Clone)]
pub(crate) enum CopyAction {
    Include { copies: bool },
    Update,
    Remove,
}

#[derive(Debug, Clone)]
pub(crate) struct CopyPattern {
    pub kind: &'static str,
    pub action: CopyAction,
    pub paths: String,
    pub exclude: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DotnetProjectFacts {
    pub name: String,
    pub project_path: PathBuf,
    pub project_dir: PathBuf,
    pub assembly_name: String,
    pub root_namespace: String,
    pub is_test: bool,
    /// MSBuild evaluated a multi-framework project without one of its
    /// frameworks, so it listed no default compile items.
    pub without_framework: bool,
    /// Static declarations indicate references the evaluated list may omit.
    #[doc(hidden)]
    pub incomplete_evaluated_references: bool,
    /// Enabled runner properties that count only if the project file sets them.
    pub runner_properties_to_confirm: Vec<&'static str>,
    pub defines: Option<BTreeSet<String>>,
    pub speculative_files: BTreeSet<PathBuf>,
    pub widened_compile_files: BTreeSet<PathBuf>,
    pub uncertain_removed_files: BTreeSet<PathBuf>,
    pub xml_error: Option<String>,
    pub import_xml_errors: BTreeMap<PathBuf, String>,
    pub unresolved_compile_includes: BTreeSet<String>,
    pub unresolved_package_references: BTreeSet<String>,
    pub unresolved_project_references: BTreeSet<String>,
    pub skipped_imports: BTreeSet<String>,
    #[doc(hidden)]
    pub item_links: BTreeSet<PathBuf>,
    pub copied_files: BTreeSet<PathBuf>,
    /// Files MSBuild may pass into compilation or generation. An unresolved include
    /// widens this to every project file outside `bin` and `obj`.
    pub build_inputs: BTreeSet<PathBuf>,
    pub(crate) build_patterns: super::project_static::BuildInputs,
    pub(crate) copy_patterns: Vec<CopyPattern>,
    pub compile_files: BTreeSet<PathBuf>,
    pub project_references: BTreeSet<PathBuf>,
    pub package_references: BTreeSet<String>,
    pub usings: BTreeSet<String>,
    pub(crate) receiver_imports: std::sync::OnceLock<super::receiver_resolution::ProjectImports>,
    /// `<InternalsVisibleTo Include="…">` friend assemblies declared by the project.
    pub internals_visible_to: BTreeSet<String>,
    pub import_directory_build_props: bool,
    pub import_directory_build_targets: bool,
    pub directory_build_props_path: DirectoryBuildPath,
    pub directory_build_targets_path: DirectoryBuildPath,
}
#[derive(Debug, Clone, Default)]
pub struct DotnetFileFacts {
    pub path: PathBuf,
    pub project: Option<PathBuf>,
    pub uncertain_resolution_projects: BTreeSet<PathBuf>,
    pub namespaces: Vec<String>,
    pub usings: Vec<String>,
    pub global_usings: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub declaration_kinds: Vec<&'static str>,
    pub(crate) visibility: super::csharp_declarations::Visibility,
    pub member_owners: BTreeMap<String, BTreeSet<String>>,
    pub member_refs: BTreeSet<(String, String)>,
    pub(crate) file_reads: super::csharp_file_reads::CSharpFileReadFacts,
    pub(crate) receiver_refs: BTreeSet<super::type_model::DotnetReceiverRef>,
    pub(crate) type_declarations: Vec<super::type_model::CSharpTypeDeclaration>,
    pub(crate) type_identities: BTreeMap<usize, String>,
    pub(crate) member_types: Vec<super::type_model::CSharpMemberType>,
    pub references: Vec<String>,
    pub has_test_methods: bool,
    pub test_classes: BTreeSet<String>,
    pub filter_blocker: Option<&'static str>,
    pub is_support: bool,
    pub(crate) attributes: AttributeFacts,
    pub has_assembly_attribute: bool,
    pub methods: Vec<String>,
    pub route_handlers: Vec<(String, String)>,
    #[doc(hidden)]
    pub routes: Vec<crate::codebase::lang_frontends::NativeRouteFact>,
    pub http_calls: Vec<String>,
    pub http_call_facts: Vec<crate::codebase::lang_frontends::NativeHttpCallFact>,
    pub(crate) has_extension: bool,
    pub(crate) invocations: super::csharp_invocations::CSharpFileInvocations,
    pub exports: super::csharp_exports::CSharpExportFacts,
    /// Syntax recovery can hide facts such as routes.
    pub has_parse_error: bool,
}

pub const SCENARIO_BLOCKER: &str = "Scenarios in .feature files have no class to list";

/// The `.feature` files of one test project.
#[derive(Debug, Clone, Default)]
pub struct FeatureProject {
    pub files: BTreeSet<PathBuf>,
    pub own_steps: bool,
}

pub(crate) type FactoryReturnKey = (String, String, bool);
pub(crate) type FactoryReturnTargets = Vec<(PathBuf, Option<String>)>;

#[derive(Debug, Clone, Default)]
pub struct DotnetFactMap {
    pub projects: BTreeMap<PathBuf, DotnetProjectFacts>,
    // Only the owners of changed copies. Package seeding and project fallback
    // require the complete catalog above and must never see this subset.
    pub(crate) discovered_copy_owners: Vec<DotnetProjectFacts>,
    pub failed_projects: BTreeSet<PathBuf>,
    pub files: BTreeMap<PathBuf, DotnetFileFacts>,
    pub files_by_namespace: HashMap<String, BTreeSet<PathBuf>>,
    pub declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub symbol_declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub(crate) type_declarations: HashMap<String, super::type_model::TypeDeclarationIndex>,
    // Qualified identity to the partial declarations in each file's contract list.
    pub(crate) type_parts: HashMap<String, Vec<(PathBuf, usize)>>,
    pub(crate) member_types: HashMap<String, HashMap<String, super::type_model::MemberTypeIndex>>,
    pub(crate) resolved_member_types:
        DashMap<String, DashMap<String, Option<Arc<super::receiver_resolution::TypeResolution>>>>,
    pub(crate) file_scopes: DashMap<PathBuf, Arc<BTreeSet<PathBuf>>>,
    pub(crate) shared_file_scopes: DashMap<BTreeSet<PathBuf>, Arc<BTreeSet<PathBuf>>>,
    pub(crate) member_refs_by_member: HashMap<String, BTreeSet<PathBuf>>,
    pub(crate) receiver_refs_by_member: HashMap<String, BTreeSet<PathBuf>>,
    pub(crate) factory_returns: HashMap<FactoryReturnKey, FactoryReturnTargets>,
    pub methods: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_project: HashMap<PathBuf, BTreeSet<PathBuf>>,
    pub feature_projects: BTreeMap<PathBuf, FeatureProject>,
    pub unread_files: BTreeSet<PathBuf>,
    pub warnings: Vec<String>,
    pub invocations_collected: bool,
}

pub(crate) use super::attribute_types::{AttributeFacts, AttributeUsage, Import};

impl DotnetFactMap {
    pub(crate) fn copy_projects(&self) -> impl Iterator<Item = &DotnetProjectFacts> {
        self.projects.values().chain(&self.discovered_copy_owners)
    }

    /// Trace deleted project inputs as graph roots even when a manual change has no diff status.
    #[doc(hidden)]
    pub fn missing_copies(&self, changed: &[PathBuf], live: &[PathBuf]) -> Vec<PathBuf> {
        let live: std::collections::HashSet<_> = live.iter().collect();
        let copied: std::collections::HashSet<_> = self
            .copy_projects()
            .flat_map(|project| project.copied_files.iter().chain(&project.build_inputs))
            .collect();
        changed
            .iter()
            .filter(|path| !live.contains(path) && copied.contains(path))
            .cloned()
            .collect()
    }
}
