use super::{manifest_files::PreparedManifests, Modules, SourceStore};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};
use syn::visit::Visit;

mod markdown;
use markdown::Documentation;

pub(crate) type Documents = dashmap::DashMap<PathBuf, Documentation>;

impl SourceStore {
    #[doc(hidden)]
    pub fn request_cargo_docs(&self) {
        self.cargo_docs.get_or_init(Default::default);
    }

    pub(crate) fn project_rust(&self, path: &Path, syntax: Result<&syn::File, &syn::Error>) {
        if let Some(plan) = self.rust_scans.get() {
            plan.project(path, syntax);
        }
        if let Ok(file) = syntax {
            self.project_cargo_docs(path, file);
        }
    }

    pub(crate) fn project_cargo_docs(&self, path: &Path, file: &syn::File) {
        if let Some(docs) = self.cargo_docs.get() {
            let mut doc = Documentation::default();
            doc.visit_file(file);
            doc.finish();
            if doc.runnable || doc.computed || !doc.includes.is_empty() {
                docs.insert(path.to_owned(), doc);
            }
        }
    }
}

#[derive(Default)]
pub struct Libraries {
    pub roots: FxHashMap<PathBuf, PathBuf>,
    // Even libraries with doctests disabled can break a dependent’s examples.
    pub inputs: FxHashMap<PathBuf, PathSet>,
    pub computed: FxHashMap<PathBuf, PathSet>,
}

pub(super) fn libraries(
    prep: &PreparedManifests,
    modules: &Modules<'_>,
    sources: &SourceStore,
) -> Libraries {
    let mut result = Libraries::default();
    let Some(docs) = sources.cargo_docs.get() else {
        return result;
    };
    if docs.is_empty() {
        return result;
    }
    let mut markdown = FxHashMap::default();
    for (dir, package) in &prep.crates {
        let Some(root) = &package.library else {
            continue;
        };
        let enabled = prep
            .raw
            .get(dir)
            .and_then(|m| m.get("lib"))
            .and_then(|lib| lib.get("doctest"))
            .and_then(toml::Value::as_bool)
            != Some(false);
        let mut pending = vec![root.as_path()];
        let mut visited = crate::fx::FxHashSet::default();
        let mut runnable = false;
        while let Some(file) = pending.pop() {
            if !visited.insert(file)
                || modules
                    .inventory
                    .get(file)
                    .is_some_and(|(_, p)| p.test_only)
            {
                continue;
            }
            pending.extend(
                modules
                    .child_file_links(file)
                    .iter()
                    .filter_map(|(_, _, child, test, _)| (!test).then_some(*child)),
            );
            pending.extend(
                modules
                    .includes_for_file(file)
                    .iter()
                    .filter_map(|(_, child, test, _)| (!test).then_some(*child)),
            );
            if !enabled {
                continue;
            }
            let Some(doc) = docs.get(file) else { continue };
            runnable |= doc.runnable;
            if doc.computed {
                result
                    .computed
                    .entry(file.to_owned())
                    .or_default()
                    .insert(dir.clone());
            }
            for include in &doc.includes {
                let path = normalize_path(&file.with_file_name(include));
                runnable |= *markdown.entry(path.clone()).or_insert_with(|| {
                    if sources.inventory().id_for_normalized_path(&path).is_none() {
                        return true;
                    }
                    read_or_record(&path, SourceLanguage::Rust, sources)
                        .is_none_or(|text| markdown::runnable(&text))
                });
                result.inputs.entry(path).or_default().insert(dir.clone());
            }
        }
        if runnable {
            result.roots.insert(dir.clone(), root.clone());
        }
        for file in visited {
            result
                .inputs
                .entry(file.to_owned())
                .or_default()
                .insert(dir.clone());
        }
    }
    result
}
