use super::compile_patterns;
mod dependencies;
mod import_condition;
mod imports;
mod membership;
mod prefix;
mod properties;
mod recovery;
mod scope;
mod traversal;
#[derive(Default)]
pub(super) struct Metadata {
    pub(super) speculative: BTreeSet<PathBuf>,
    pub(super) widened: BTreeSet<PathBuf>,
    pub(super) uncertain_removed: BTreeSet<PathBuf>,
    pub(super) error: Option<String>,
    pub(super) unresolved_includes: BTreeSet<String>,
    pub(super) skipped_imports: BTreeSet<String>,
    pub(super) package_references: BTreeSet<String>,
    pub(super) project_references: BTreeSet<PathBuf>,
    pub(super) unresolved_package_references: BTreeSet<String>,
    pub(super) unresolved_project_references: BTreeSet<String>,
}
use crate::codebase::ts_source::SourceStore;
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const CONDITIONAL: u8 = 1;
const RECOVERED: u8 = 2;
const POSITIONAL: u8 = 4;
pub(super) const IMPORT_VISIT_CAP: usize = 64;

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
        import_switches: Vec::new(),
        import_switch_at: 0,
        import_targets: Vec::new(),
        import_target_at: 0,
        props: Some(true),
        targets: Some(true),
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
    let recovered;
    let project = match Document::parse(xml) {
        Ok(project) => project,
        Err(error) => {
            items.metadata.error = Some(error.to_string());
            items.fallback();
            recovered = recovery::prefix(xml, error.pos());
            let Ok(project) = Document::parse(&recovered) else {
                return;
            };
            project
        }
    };
    // A malformed suffix may re-include any removed file. Recovered
    // additions are possible members, never proof that an alias is active.
    let incomplete = if items.metadata.error.is_some() {
        RECOVERED
    } else {
        0
    };
    // Only implicit SDK imports wrap the project body.
    let root = project.root_element();
    let implicit = attribute(root, "Sdk").is_some()
        || !root.children().any(|node| {
            node.tag_name().name().eq_ignore_ascii_case("Import")
                && attribute(node, "Sdk").is_some()
        });
    // Properties are evaluated before items, imports included. A later
    // property group therefore wins over an earlier compile removal.
    if implicit {
        items.sdk_props(incomplete, Phase::Properties);
    }
    items.walk(
        &project,
        project_path,
        directory,
        incomplete,
        Phase::Properties,
    );
    if implicit {
        items.sdk_targets(incomplete, Phase::Properties);
    }
    if implicit {
        items.sdk_props(incomplete, Phase::Items);
    }
    items.walk(&project, project_path, directory, incomplete, Phase::Items);
    if implicit {
        items.sdk_targets(incomplete, Phase::Items);
    }
    // An explicit SDK import never calls sdk_props, so defaults stay here.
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
    import_switches: Vec<Option<bool>>,
    import_switch_at: usize,
    import_targets: Vec<ResolvedImport>,
    import_target_at: usize,
    // Unknown switches allow inherited additions but cannot prove removals.
    props: Option<bool>,
    targets: Option<bool>,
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
