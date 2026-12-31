//! Request-owned lookup for explicitly configured generated declarations.
mod declarations;
mod usage;
mod warnings;
use super::SourceStore;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use warnings::Warnings;

#[derive(Debug, Default)]
pub(crate) struct Catalog {
    projects: Vec<Project>,
    warnings: Vec<crate::tests::Warning>,
    declarations: BTreeSet<PathBuf>,
}
#[derive(Debug)]
struct Project {
    root: PathBuf,
    include: GlobSet,
    exclude: GlobSet,
    names: HashMap<String, (PathBuf, String)>,
}
fn globs(patterns: &[String]) -> anyhow::Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(pattern)?);
    }
    Ok(builder.build()?)
}
impl SourceStore {
    pub(crate) fn configure_auto_imports(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
    ) -> anyhow::Result<()> {
        if !config
            .projects
            .values()
            .any(|p| !p.auto_import_declarations.is_empty())
        {
            return Ok(());
        }
        let mut catalog = Catalog::default();
        let mut parsed = BTreeMap::new();
        let mut warnings = Warnings::default();
        for project in config
            .projects
            .values()
            .filter(|p| !p.auto_import_declarations.is_empty())
        {
            let base = normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                root,
                project.root.as_deref().unwrap_or("."),
            ));
            let mut scope = Project {
                root: base.clone(),
                include: globs(&project.include)?,
                exclude: globs(&project.exclude)?,
                names: HashMap::new(),
            };
            let mut pending: Vec<_> = project
                .auto_import_declarations
                .iter()
                .map(|p| {
                    normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(&base, p))
                })
                .collect();
            let mut seen = BTreeSet::new();
            while let Some(path) = pending.pop() {
                if !seen.insert(path.clone()) {
                    continue;
                }
                catalog.declarations.insert(path.clone());
                let data = parsed
                    .entry(path.clone())
                    .or_insert_with(|| declarations::read(self, root, &path, &mut warnings));
                let dir = path.parent().unwrap_or(&base);
                pending.extend(
                    data.references
                        .iter()
                        .filter_map(|spec| declarations::reference(dir, spec)),
                );
                scope.add_entries(self, root, &path, data, &mut warnings);
            }
            catalog.projects.push(scope);
        }
        catalog
            .projects
            .sort_by_key(|p| std::cmp::Reverse(p.root.components().count()));
        catalog.warnings = warnings.finish(root);
        if self.auto_imports.set(catalog).is_ok() {
            for warning in self.auto_import_warnings() {
                eprintln!("warning: {}", warning.message);
            }
        }
        Ok(())
    }

    fn auto_import_target(&self, path: &Path) -> Option<PathBuf> {
        let visible = |p: &Path| self.inventory().id_for_normalized_path(p).is_some();
        if visible(path) {
            return Some(path.to_owned());
        }
        for ext in ["ts", "tsx", "js", "jsx", "mts", "mjs", "cts", "cjs", "vue"] {
            for candidate in [
                path.with_added_extension(ext),
                path.join("index").with_extension(ext),
            ] {
                if visible(&candidate) {
                    return Some(candidate);
                }
            }
        }
        None
    }

    pub(crate) fn auto_vue(&self, path: &Path) -> bool {
        self.auto_imports.get().is_some_and(|c| {
            path.extension().is_some_and(|e| e == "vue") && c.project(path).is_some()
        })
    }
}
impl Catalog {
    fn project(&self, path: &Path) -> Option<&Project> {
        self.projects.iter().find(|p| {
            path.strip_prefix(&p.root).is_ok_and(|rel| {
                (p.include.is_empty() || p.include.is_match(rel)) && !p.exclude.is_match(rel)
            })
        })
    }
    pub(crate) fn declaration(&self, path: &Path) -> bool {
        self.declarations.contains(path)
    }
}

impl Project {
    fn add_entries(
        &mut self,
        store: &SourceStore,
        root: &Path,
        path: &Path,
        data: &declarations::Declarations,
        warnings: &mut Warnings,
    ) {
        let dir = path.parent().unwrap_or(root);
        for (name, spec, export) in &data.entries {
            // Nuxt also lists virtual modules, packages and relative paths into node_modules.
            if !spec.starts_with('.') && !Path::new(spec).is_absolute() {
                continue;
            }
            let target = normalize_path(&dir.join(spec));
            if !target.starts_with(root)
                || target.components().any(|c| c.as_os_str() == "node_modules")
            {
                continue;
            }
            if let Some(file) = store.auto_import_target(&target) {
                self.names.insert(name.clone(), (file, export.clone()));
            } else {
                warnings.insert(path,format!(
                    "{} refers to missing source {spec}. Regenerate declarations. Results may be incomplete.",
                    path.display()
                ));
            }
        }
    }
}
