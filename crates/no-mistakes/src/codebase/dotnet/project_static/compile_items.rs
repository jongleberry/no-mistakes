use super::compile_patterns;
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
    directory: &Path,
    inventory: &[PathBuf],
    sources: Option<&SourceStore>,
    files: &mut BTreeSet<PathBuf>,
    metadata: &mut Metadata,
) {
    let mut items = Items {
        metadata,
        directory,
        inventory,
        sources,
        defaults: std::mem::take(files),
        files,
        seen: BTreeMap::new(),
        properties: BTreeMap::new(),
        import_switches: Vec::new(),
        import_switch_at: 0,
        props: Some(true),
        targets: Some(true),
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
    items.walk(&project, directory, incomplete, Phase::Properties);
    if implicit {
        items.inherited(
            "Directory.Build.targets",
            items.targets,
            incomplete,
            Phase::Properties,
        );
    }
    if implicit {
        items.sdk_props(incomplete, Phase::Items);
    }
    items.walk(&project, directory, incomplete, Phase::Items);
    if implicit {
        items.inherited(
            "Directory.Build.targets",
            items.targets,
            incomplete,
            Phase::Items,
        );
    }
    // An explicit SDK import never calls sdk_props, so defaults stay here.
    items.files.append(&mut items.defaults);
}

struct Items<'a> {
    metadata: &'a mut Metadata,
    directory: &'a Path,
    inventory: &'a [PathBuf],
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
    defaults_unproven: bool,
    compile_operations: usize,
    setting_operations: usize,
}

impl Items<'_> {
    fn sdk_props(&mut self, uncertainty: u8, phase: Phase) {
        // SDK defaults are added after Directory.Build.props, before project items.
        self.inherited("Directory.Build.props", self.props, uncertainty, phase);
        if phase != Phase::Items {
            return;
        }
        if uncertainty == 0 && !self.defaults_unproven {
            for path in &self.defaults {
                self.metadata.widened.remove(path);
                self.metadata.speculative.remove(path);
            }
        }
        self.files.append(&mut self.defaults);
    }

    fn inherited(&mut self, name: &str, enabled: Option<bool>, uncertainty: u8, phase: Phase) {
        // The item pass replays the switch from the property pass. A later
        // assignment must not skip an import that already happened.
        let enabled = if phase == Phase::Properties {
            self.import_switches.push(enabled);
            enabled
        } else {
            let recorded = self.import_switches.get(self.import_switch_at).copied();
            self.import_switch_at += 1;
            recorded.unwrap_or(enabled)
        };
        if enabled == Some(false) {
            return;
        }
        if let Some(path) = self
            .directory
            .ancestors()
            .map(|dir| dir.join(name))
            .find(|p| self.inventory.contains(p))
        {
            let uncertain = if enabled.is_none() {
                uncertainty | CONDITIONAL
            } else {
                uncertainty
            };
            self.import(path, uncertain, phase);
        }
    }

    fn fallback(&mut self) {
        self.props = None;
        self.targets = None;
        self.defaults_unproven = true;
        // A later import may add an earlier removal back into Compile.
        self.possible_widened(super::default_compile_files(self.inventory, self.directory));
    }
}
