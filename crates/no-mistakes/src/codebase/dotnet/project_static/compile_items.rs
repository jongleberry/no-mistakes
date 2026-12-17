use super::compile_patterns;
mod membership;
mod recovery;
mod scope;
#[derive(Default)]
pub(super) struct Metadata {
    pub(super) speculative: BTreeSet<PathBuf>,
    pub(super) widened: BTreeSet<PathBuf>,
    pub(super) uncertain_removed: BTreeSet<PathBuf>,
    pub(super) error: Option<String>,
    pub(super) unresolved_includes: BTreeSet<String>,
}
use crate::codebase::ts_source::SourceStore;
use roxmltree::{Document, Node};
use scope::uncertain_scope;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
        seen: BTreeSet::new(),
        props: Some(true),
        targets: Some(true),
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
    let incomplete = items.metadata.error.is_some();
    // Only implicit SDK imports wrap the project body.
    let root = project.root_element();
    let implicit = attribute(root, "Sdk").is_some()
        || !root.children().any(|node| {
            node.tag_name().name().eq_ignore_ascii_case("Import")
                && attribute(node, "Sdk").is_some()
        });
    if implicit {
        items.sdk_props(incomplete);
    }
    items.document(&project, directory, incomplete);
    items.files.append(&mut items.defaults);
    if implicit {
        items.inherited("Directory.Build.targets", items.targets, incomplete);
    }
}

struct Items<'a> {
    metadata: &'a mut Metadata,
    directory: &'a Path,
    inventory: &'a [PathBuf],
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    defaults: BTreeSet<PathBuf>,
    seen: BTreeSet<PathBuf>,
    // Unknown switches allow inherited additions but cannot prove removals.
    props: Option<bool>,
    targets: Option<bool>,
}

impl Items<'_> {
    fn sdk_props(&mut self, uncertain: bool) {
        // SDK defaults are added after Directory.Build.props, before project items.
        self.inherited("Directory.Build.props", self.props, uncertain);
        self.files.append(&mut self.defaults);
    }

    fn inherited(&mut self, name: &str, enabled: Option<bool>, conditional: bool) {
        if enabled == Some(false) {
            return;
        }
        if let Some(path) = self
            .directory
            .ancestors()
            .map(|dir| dir.join(name))
            .find(|p| self.inventory.contains(p))
        {
            self.import(path, conditional || enabled.is_none());
        }
    }

    fn fallback(&mut self) {
        self.props = None;
        self.targets = None;
        // A later import may add an earlier removal back into Compile.
        self.possible_widened(super::default_compile_files(self.inventory, self.directory));
    }

    fn import(&mut self, path: PathBuf, conditional: bool) {
        if self.seen.len() >= 64 || !self.inventory.contains(&path) {
            self.fallback();
            return;
        }
        if !self.seen.insert(path.clone()) {
            return;
        }
        let Some(xml) = SourceStore::read_optional(self.sources, &path) else {
            self.fallback();
            return;
        };
        let recovered;
        let mut incomplete = false;
        let document = match Document::parse(xml.as_ref()) {
            Ok(document) => Some(document),
            Err(error) => {
                incomplete = true;
                self.metadata.error.get_or_insert(error.to_string());
                self.fallback();
                recovered = recovery::prefix(xml.as_ref(), error.pos());
                Document::parse(&recovered).ok()
            }
        };
        if let Some(document) = document {
            self.document(
                &document,
                path.parent().unwrap_or(self.directory),
                conditional || incomplete,
            );
        }
    }

    fn setting(&mut self, item: Node<'_, '_>, uncertain: bool) {
        let name = item.tag_name().name();
        let switch = if name.eq_ignore_ascii_case("ImportDirectoryBuildProps") {
            &mut self.props
        } else if name.eq_ignore_ascii_case("ImportDirectoryBuildTargets") {
            &mut self.targets
        } else {
            return;
        };
        let value = item
            .text()
            .and_then(|text| text.trim().to_ascii_lowercase().parse().ok());
        *switch = value.filter(|_| !uncertain || *switch == value);
    }

    fn import_item(&mut self, item: Node<'_, '_>, base: &Path, uncertain: bool) {
        if let Some(value) = attribute(item, "Project") {
            let sdk = attribute(item, "Sdk").map(|_| scope::sdk_path(value));
            if sdk.as_deref() == Some("sdk.props") {
                self.sdk_props(uncertain);
            } else if sdk.as_deref() == Some("sdk.targets") {
                self.inherited("Directory.Build.targets", self.targets, uncertain);
            } else {
                self.import(super::resolve_msbuild_path(base, value), uncertain);
            }
        }
    }

    fn document(&mut self, document: &Document<'_>, base: &Path, conditional: bool) {
        for item in document.descendants().filter(Node::is_element) {
            let name = item.tag_name().name();
            let uncertain = conditional || uncertain_scope(item);
            if name.eq_ignore_ascii_case("Import") {
                self.import_item(item, base, uncertain);
            } else if item.parent_element().is_some_and(|parent| {
                parent
                    .tag_name()
                    .name()
                    .eq_ignore_ascii_case("PropertyGroup")
            }) {
                self.setting(item, uncertain);
            } else if name.eq_ignore_ascii_case("Compile")
                && item.parent_element().is_some_and(|parent| {
                    parent.tag_name().name().eq_ignore_ascii_case("ItemGroup")
                })
            {
                self.compile(item, uncertain);
            }
        }
    }
}
