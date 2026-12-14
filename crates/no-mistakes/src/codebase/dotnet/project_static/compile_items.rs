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
        removed: BTreeSet::new(),
    };
    items.inherited("Directory.Build.props");
    items.document(xml, directory, false);
    items.inherited("Directory.Build.targets");
}

struct Items<'a> {
    directory: &'a Path,
    inventory: &'a [PathBuf],
    sources: Option<&'a SourceStore>,
    files: &'a mut BTreeSet<PathBuf>,
    seen: BTreeSet<PathBuf>,
    removed: BTreeSet<PathBuf>,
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
        // A possible addition cannot undo a definite removal. A concrete
        // later Include can still reintroduce the file.
        let local = super::default_compile_files(self.inventory, self.directory);
        self.files.extend(local.difference(&self.removed).cloned());
    }

    fn import(&mut self, path: PathBuf, conditional: bool) {
        if self.seen.len() >= 64 || !self.inventory.contains(&path) {
            self.fallback();
            return;
        }
        if !self.seen.insert(path.clone()) {
            return;
        }
        if let Some(xml) = SourceStore::read_optional(self.sources, &path) {
            self.document(&xml, path.parent().unwrap_or(self.directory), conditional);
        } else {
            self.fallback();
        }
    }

    fn document(&mut self, xml: &str, base: &Path, conditional: bool) {
        let Ok(document) = Document::parse(xml) else {
            self.fallback();
            return;
        };
        for item in document.descendants().filter(Node::is_element) {
            let name = item.tag_name().name();
            let uncertain = conditional
                || item
                    .ancestors()
                    .any(|node| attribute(node, "Condition").is_some());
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
                    .difference(&self.removed)
                    .filter(|file| !excluded.contains(*file))
                    .cloned(),
            );
        }
        files.extend(paths("Include").filter(|file| !excluded.contains(file)));
        // Unknown build conditions cannot prove that a file was removed.
        if !uncertain {
            for path in paths("Remove") {
                files.remove(&path);
                self.removed.insert(path);
            }
        }
    }
}
