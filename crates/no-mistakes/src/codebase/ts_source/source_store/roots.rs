use super::{Arc, DashMap, OnceLock, Path, PathBuf, SourceStore};
use crate::codebase::config::InferredRoots;
use crate::config::v2::schema::{Project, ProjectType};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum RootKind {
    Nextjs,
    Remix,
    Vitejs,
}
type RootCell = Arc<OnceLock<Option<PathBuf>>>;
#[derive(Default)]
pub(super) struct InferredRootCache {
    pub(super) slots: DashMap<(PathBuf, RootKind), RootCell>,
    errors: DashMap<PathBuf, String>,
}
pub(super) type InferredRootSlots = OnceLock<InferredRootCache>;

impl SourceStore {
    pub fn inferred_roots_for_projects<'a>(
        &self,
        root: &Path,
        projects: impl Iterator<Item = &'a Project>,
    ) -> InferredRoots {
        let mut inferred = InferredRoots::default();
        for project in projects.filter(|project| project.root.is_none()) {
            let (kind, slot) = match project.type_ {
                Some(ProjectType::Nextjs) => (RootKind::Nextjs, &mut inferred.nextjs),
                Some(ProjectType::Remix) => (RootKind::Remix, &mut inferred.remix),
                Some(ProjectType::Vitejs) => (RootKind::Vitejs, &mut inferred.vitejs),
                _ => continue,
            };
            if slot.is_none() {
                *slot = Some(self.inferred_root(root, kind));
            }
        }
        inferred
    }

    pub(crate) fn record_inferred_root_error(&self, path: &Path, error: &std::io::Error) {
        let normalized = crate::codebase::ts_resolver::normalize_path(path);
        self.inferred_roots
            .get_or_init(Default::default)
            .errors
            .insert(normalized, error.to_string());
    }

    #[doc(hidden)]
    pub fn inferred_root_errors(&self) -> Vec<(PathBuf, String)> {
        let mut errors: Vec<_> = self
            .inferred_roots
            .get()
            .into_iter()
            .flat_map(|cache| cache.errors.iter())
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect();
        errors.sort_by(|a, b| a.0.cmp(&b.0));
        errors
    }

    #[doc(hidden)]
    pub fn inferred_root_failures(
        &self,
        root: &Path,
    ) -> Vec<crate::codebase::check_outcome::CheckFailure> {
        let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
        self.inferred_root_errors()
            .into_iter()
            .map(
                |(path, error)| crate::codebase::check_outcome::CheckFailure {
                    consumer: "project-root-inference".to_string(),
                    file: Some(
                        path.strip_prefix(&normalized_root)
                            .unwrap_or(&path)
                            .to_path_buf(),
                    ),
                    property: None,
                    message: format!(
                        "could not read Vite config for project root inference: {error}"
                    ),
                },
            )
            .collect()
    }

    fn inferred_root(&self, root: &Path, kind: RootKind) -> Option<PathBuf> {
        let root = crate::codebase::ts_resolver::normalize_path(root);
        let slot = self
            .inferred_roots
            .get_or_init(Default::default)
            .slots
            .entry((root.clone(), kind))
            .or_insert_with(|| Arc::new(OnceLock::new()))
            .clone();
        slot.get_or_init(|| {
            let paths = crate::codebase::ts_source::discover_files_from_visible(
                root.as_path(),
                &[],
                &self.inventory.paths(),
            );
            match kind {
                RootKind::Nextjs => {
                    crate::codebase::config::infer_nextjs_root_from_visible(&root, &paths)
                }
                RootKind::Remix => InferredRoots::remix_from_sources(&root, &paths, self),
                RootKind::Vitejs => InferredRoots::vitejs_from_sources(&root, &paths, self),
            }
        })
        .clone()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
