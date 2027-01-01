use super::compile_patterns;
pub(super) mod build_inputs;
mod copied_files;
mod dependencies;
mod directory_build;
mod import_condition;
mod imports;
mod linked_globs;
mod membership;
mod prefix;
mod properties;
mod recovery;
mod resource_defaults;
mod scope;
mod traversal;
use crate::codebase::dotnet::DirectoryBuildPath;
use crate::codebase::ts_source::SourceStore;
use roxmltree::Node;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Metadata {
    resources: resource_defaults::Resources,
    pub(super) item_links: BTreeSet<PathBuf>,
    pub(super) copied_files: BTreeSet<PathBuf>,
    pub(super) build_inputs: build_inputs::BuildInputs,
    pub(super) copy_patterns: Vec<super::super::types::CopyPattern>,
    pub(super) speculative: BTreeSet<PathBuf>,
    pub(super) widened: BTreeSet<PathBuf>,
    pub(super) uncertain_removed: BTreeSet<PathBuf>,
    pub(super) error: Option<String>,
    pub(super) import_errors: BTreeMap<PathBuf, String>,
    pub(super) unresolved_includes: BTreeSet<String>,
    pub(super) skipped_imports: BTreeSet<String>,
    pub(super) package_references: BTreeSet<String>,
    pub(super) project_references: BTreeSet<PathBuf>,
    pub(super) unresolved_package_references: BTreeSet<String>,
    pub(super) unresolved_project_references: BTreeSet<String>,
    pub(super) directory_build_props_path: DirectoryBuildPath,
    pub(super) directory_build_targets_path: DirectoryBuildPath,
}

const CONDITIONAL: u8 = 1;
const RECOVERED: u8 = 2;
const POSITIONAL: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Properties,
    Items,
}

#[derive(Clone, Copy)]
struct Visit {
    uncertainty: u8,
    item_operations: usize,
    setting_operations: usize,
    items_applied: bool,
}

fn attribute<'a>(item: Node<'a, '_>, name: &str) -> Option<&'a str> {
    item.attributes()
        .find(|attr| attr.name().eq_ignore_ascii_case(name))
        .map(|attr| attr.value())
}

#[derive(Clone)]
enum ResolvedImport {
    File(PathBuf),
    Skipped { path: PathBuf, reason: &'static str },
    OptionalMissing,
}

pub(super) struct Inventory<'a> {
    pub(super) files: &'a [PathBuf],
    pub(super) set: &'a crate::fx::FxHashSet<&'a Path>,
}

pub(super) fn apply<'a>(
    xml: &str,
    project_path: &Path,
    directory: &'a Path,
    inventory: Inventory<'a>,
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    metadata: &'a mut Metadata,
) {
    let mut items = Items {
        metadata,
        directory,
        inventory: inventory.files,
        inventory_set: inventory.set,
        sources,
        defaults: std::mem::take(files),
        files,
        seen: BTreeMap::new(),
        properties: BTreeMap::new(),
        import_resolutions: Vec::new(),
        import_at: 0,
        import_targets: Vec::new(),
        import_target_at: 0,
        props: Some(true),
        targets: Some(true),
        props_path: DirectoryBuildPath::Auto,
        targets_path: DirectoryBuildPath::Auto,
        packages: Some(true),
        manage_central_versions: None,
        defaults_unproven: false,
        item_operations: 0,
        setting_operations: 0,
        package_references: BTreeSet::new(),
        global_package_references: BTreeSet::new(),
        unresolved_package_references: BTreeSet::new(),
        unresolved_global_package_references: BTreeSet::new(),
    };
    let mut recovered = String::new();
    let (project, error) = recovery::parse_project_xml(xml, &mut recovered);
    let incomplete = if let Some(error) = error {
        items.metadata.error = Some(error);
        items.fallback();
        RECOVERED
    } else {
        0
    };
    let Some(project) = project else {
        return;
    };
    items.metadata.resources.sdk = super::usings::is_sdk_project(&super::strip_xml_comments(xml));
    let root = project.root_element();
    let implicit = attribute(root, "Sdk").is_some()
        || !root.children().any(|node| {
            node.tag_name().name().eq_ignore_ascii_case("Import")
                && attribute(node, "Sdk").is_some()
        });
    for phase in [Phase::Properties, Phase::Items] {
        if implicit {
            items.sdk_props(incomplete, phase);
        }
        items.walk(&project, project_path, directory, incomplete, phase);
        if implicit {
            items.sdk_targets(incomplete, phase);
        }
    }
    items.read_items(&project);
    items.files.append(&mut items.defaults);
    items.finalize_dependencies();
}

struct Items<'a> {
    metadata: &'a mut Metadata,
    directory: &'a Path,
    inventory: &'a [PathBuf],
    inventory_set: &'a crate::fx::FxHashSet<&'a Path>,
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    defaults: BTreeSet<PathBuf>,
    seen: BTreeMap<PathBuf, Visit>,
    properties: BTreeMap<String, String>,
    import_resolutions: Vec<(Option<bool>, DirectoryBuildPath)>,
    import_at: usize,
    import_targets: Vec<ResolvedImport>,
    import_target_at: usize,
    props: Option<bool>,
    targets: Option<bool>,
    props_path: DirectoryBuildPath,
    targets_path: DirectoryBuildPath,
    packages: Option<bool>,
    manage_central_versions: Option<bool>,
    defaults_unproven: bool,
    item_operations: usize,
    setting_operations: usize,
    package_references: BTreeSet<String>,
    global_package_references: BTreeSet<String>,
    unresolved_package_references: BTreeSet<String>,
    unresolved_global_package_references: BTreeSet<String>,
}

impl Items<'_> {
    pub(super) fn invalidate_directory_build_paths(&mut self) {
        if matches!(self.props_path, DirectoryBuildPath::Explicit(_)) {
            self.props_path =
                DirectoryBuildPath::Unresolved("$(DirectoryBuildPropsPath)".to_string());
        }
        if matches!(self.targets_path, DirectoryBuildPath::Explicit(_)) {
            self.targets_path =
                DirectoryBuildPath::Unresolved("$(DirectoryBuildTargetsPath)".to_string());
        }
    }

    pub(super) fn fallback(&mut self) {
        self.props = None;
        self.targets = None;
        self.packages = None;
        self.manage_central_versions = None;
        self.invalidate_directory_build_paths();
        self.defaults_unproven = true;
        self.possible_widened(super::default_compile_files(self.inventory, self.directory));
    }
}
