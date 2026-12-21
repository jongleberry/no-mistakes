use super::compile_patterns;
mod dependencies;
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
    compile_operations: usize,
    setting_operations: usize,
    items_applied: bool,
}

fn attribute<'a>(item: Node<'a, '_>, name: &str) -> Option<&'a str> {
    item.attributes()
        .find(|attr| attr.name().eq_ignore_ascii_case(name))
        .map(|attr| attr.value())
}

pub(super) fn apply(
    xml: &str,
    project_path: &Path,
    directory: &Path,
    inventory: &[PathBuf],
    sources: Option<&SourceStore>,
    files: &mut BTreeSet<PathBuf>,
    metadata: &mut Metadata,
) {
    let inventory_set = inventory.iter().map(PathBuf::as_path).collect();
    let mut items = Items {
        metadata,
        directory,
        inventory,
        inventory_set,
        sources,
        defaults: std::mem::take(files),
        files,
        seen: BTreeMap::new(),
        properties: BTreeMap::new(),
        import_switches: Vec::new(),
        import_switch_at: 0,
        props: Some(true),
        targets: Some(true),
        packages: Some(true),
        manage_central_versions: None,
        defaults_unproven: false,
        compile_operations: 0,
        setting_operations: 0,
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
}

struct Items<'a> {
    metadata: &'a mut Metadata,
    directory: &'a Path,
    inventory: &'a [PathBuf],
    inventory_set: crate::fx::FxHashSet<&'a Path>,
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    defaults: BTreeSet<PathBuf>,
    seen: BTreeMap<PathBuf, Visit>,
    properties: BTreeMap<String, String>,
    import_switches: Vec<Option<bool>>,
    import_switch_at: usize,
    // Unknown switches allow inherited additions but cannot prove removals.
    props: Option<bool>,
    targets: Option<bool>,
    packages: Option<bool>,
    manage_central_versions: Option<bool>,
    defaults_unproven: bool,
    compile_operations: usize,
    setting_operations: usize,
}
