use super::compile_patterns;
use crate::codebase::ts_source::SourceStore;
use roxmltree::{Document, Node};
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
) {
    let mut items = Items {
        directory,
        inventory,
        sources,
        files,
        seen: BTreeSet::new(),
        props: Some(true),
        targets: Some(true),
    };
    let Ok(project) = Document::parse(xml) else {
        items.fallback();
        return;
    };
    // Only implicit SDK imports wrap the project body.
    let root = project.root_element();
    let implicit = attribute(root, "Sdk").is_some()
        || !root.children().any(|node| {
            node.tag_name().name().eq_ignore_ascii_case("Import")
                && attribute(node, "Sdk").is_some()
        });
    if implicit {
        items.inherited("Directory.Build.props", items.props, false);
    }
    items.document(&project, directory, false);
    if implicit {
        items.inherited("Directory.Build.targets", items.targets, false);
    }
}

// An item in a Target runs only at execution time. Choose branches (including
// Otherwise) and conditional imports cannot establish definite removals.
fn uncertain_scope(item: Node<'_, '_>) -> bool {
    item.ancestors().any(|node| {
        attribute(node, "Condition").is_some()
            || ["Target", "Choose"]
                .iter()
                .any(|tag| node.tag_name().name().eq_ignore_ascii_case(tag))
    })
}

struct Items<'a> {
    directory: &'a Path,
    inventory: &'a [PathBuf],
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    seen: BTreeSet<PathBuf>,
    // Unknown switches allow inherited additions but cannot prove removals.
    props: Option<bool>,
    targets: Option<bool>,
}

impl Items<'_> {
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
        self.files
            .extend(super::default_compile_files(self.inventory, self.directory));
    }

    fn import(&mut self, path: PathBuf, conditional: bool) {
        if self.seen.len() >= 64 || !self.inventory.contains(&path) {
            self.fallback();
            return;
        }
        if !self.seen.insert(path.clone()) {
            return;
        }
        let xml = SourceStore::read_optional(self.sources, &path);
        if let Some(document) = xml.as_deref().and_then(|xml| Document::parse(xml).ok()) {
            self.document(
                &document,
                path.parent().unwrap_or(self.directory),
                conditional,
            );
        } else {
            self.fallback();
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
            let sdk = attribute(item, "Sdk").is_some();
            if sdk && value.eq_ignore_ascii_case("Sdk.props") {
                self.inherited("Directory.Build.props", self.props, uncertain);
            } else if sdk && value.eq_ignore_ascii_case("Sdk.targets") {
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

    fn compile(&mut self, item: Node<'_, '_>, uncertain: bool) {
        let directory = self.directory;
        let inventory = self.inventory;
        let files = &mut self.files;
        // XML decoding must precede MSBuild list splitting. For example,
        // the semicolon in R&amp;D belongs to a single path component.
        let paths = |name| {
            attribute(item, name)
                .into_iter()
                .flat_map(|list| list.split(';'))
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .flat_map(|value| compile_patterns::expand(directory, value, inventory))
        };
        // Exclusions affect only this Include, never earlier additions.
        let excluded: BTreeSet<_> = paths("Exclude").collect();
        if attribute(item, "Include")
            .is_some_and(|value| ["$(", "@(", "%("].iter().any(|token| value.contains(token)))
        {
            files.extend(
                super::default_compile_files(inventory, directory)
                    .into_iter()
                    .filter(|file| !excluded.contains(file)),
            );
        }
        files.extend(paths("Include").filter(|file| !excluded.contains(file)));
        // Unknown build conditions cannot prove that a file was removed.
        if !uncertain {
            for path in paths("Remove") {
                files.remove(&path);
            }
        }
    }
}
