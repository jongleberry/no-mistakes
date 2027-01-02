//! Request-owned lookup for explicitly configured generated declarations.
mod declarations;
mod registrations;
mod usage;
mod warnings;
use super::SourceStore;
use crate::codebase::rules::{path_filter::GlobMatcher, target_roots::target_project_root};
use crate::codebase::ts_resolver::{normalize_path, ImportResolver};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use warnings::Warnings;

#[derive(Debug, Default)]
pub(crate) struct Catalog {
    repository: PathBuf,
    projects: Vec<Project>,
    warnings: Vec<crate::tests::Warning>,
    declarations: BTreeSet<PathBuf>,
}
#[derive(Debug)]
struct Project {
    root: PathBuf,
    include: GlobMatcher,
    exclude: GlobMatcher,
    names: HashMap<String, (PathBuf, String)>,
}
impl SourceStore {
    pub(crate) fn configure_auto_imports(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
    ) -> anyhow::Result<()> {
        let configured = config
            .projects
            .iter()
            .filter(|(_, p)| !p.auto_import_declarations.is_empty());
        if configured.clone().next().is_none() {
            return Ok(());
        }
        let mut inferred =
            self.inferred_roots_for_projects(root, configured.clone().map(|(_, p)| p));
        let mut catalog = Catalog {
            repository: root.to_owned(),
            ..Catalog::default()
        };
        let mut parsed = BTreeMap::new();
        let mut warnings = Warnings::default();
        for (name, project) in configured {
            let Some(base) = target_project_root(root, project, &mut inferred) else {
                for file in &project.auto_import_declarations {
                    warnings.insert(
                        &no_mistakes_invocation::RepoPath::resolve_os_path(root, file),
                        format!(
                            "Cannot infer root for project `{name}` to locate autoImportDeclarations `{file}`. Set `projects.{name}.root`. Results may be incomplete."
                        ),
                    );
                }
                continue;
            };
            let base = normalize_path(&base);
            let mut scope = Project {
                root: base.clone(),
                include: GlobMatcher::new(&project.include, &format!("project `{name}` include"))?,
                exclude: GlobMatcher::new(&project.exclude, &format!("project `{name}` exclude"))?,
                names: HashMap::new(),
            };
            let mut pending = VecDeque::from(project.declaration_paths(root, name, &base)?);
            let mut seen = BTreeSet::new();
            while let Some(path) = pending.pop_front() {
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
        if let Some(target) = ImportResolver::resolve_explicit_file(path, visible) {
            return Some(target);
        }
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

    pub(crate) fn is_auto_import_declaration(&self, path: &Path) -> bool {
        self.auto_imports.get().is_some_and(|c| c.declaration(path))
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
            if !path.starts_with(&p.root) {
                return false;
            }
            let repo = relative_slash_path(&self.repository, path);
            let local = relative_slash_path(&p.root, path);
            let matches = |glob: &GlobMatcher| glob.is_match(&repo) || glob.is_match(&local);
            (p.include.is_empty() || matches(&p.include)) && !matches(&p.exclude)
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
