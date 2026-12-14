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
    };
    let Ok(project) = Document::parse(xml) else {
        items.fallback();
        return;
    };
    if enabled(&project, "ImportDirectoryBuildProps") {
        items.inherited("Directory.Build.props");
    }
    items.document(&project, directory, false);
    if enabled(&project, "ImportDirectoryBuildTargets") {
        items.inherited("Directory.Build.targets");
    }
}

// Only unconditional project properties can prove an implicit import is off.
fn enabled(project: &Document<'_>, property: &str) -> bool {
    project
        .root_element()
        .children()
        .filter(|node| node.tag_name().name().eq_ignore_ascii_case("PropertyGroup"))
        .flat_map(|group| group.children())
        .rev()
        .find(|node| node.tag_name().name().eq_ignore_ascii_case(property))
        .is_none_or(|node| {
            uncertain_scope(node)
                || !node
                    .text()
                    .is_some_and(|value| value.trim().eq_ignore_ascii_case("false"))
        })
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
}

impl Items<'_> {
    fn inherited(&mut self, name: &str) {
        if let Some(path) = self
            .directory
            .ancestors()
            .map(|dir| dir.join(name))
            .find(|p| self.inventory.contains(p))
        {
            self.import(path, false);
        }
    }

    fn fallback(&mut self) {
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

    fn document(&mut self, document: &Document<'_>, base: &Path, conditional: bool) {
        for item in document.descendants().filter(Node::is_element) {
            let name = item.tag_name().name();
            let uncertain = conditional || uncertain_scope(item);
            if name.eq_ignore_ascii_case("Import") {
                if let Some(value) = attribute(item, "Project") {
                    self.import(super::resolve_msbuild_path(base, value), uncertain);
                }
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
