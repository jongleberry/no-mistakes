use crate::codebase::lang_frontends::GoModuleBoundaries;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::ConfigProject;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Precomputed Go module boundaries and project roots for one discovery pass.
pub(in crate::codebase::test_discovery) struct ProjectScope<'a> {
    state: Option<(Cow<'a, GoModuleBoundaries>, Vec<Option<PathBuf>>)>,
}

impl<'a> ProjectScope<'a> {
    pub(in crate::codebase::test_discovery) fn new(
        request: &super::super::DiscoveryRequest<'a>,
        projects: &[ConfigProject],
    ) -> Self {
        if request.runner != super::super::TestRunner::Go {
            return Self { state: None };
        }
        let boundaries = match request.go_module_boundaries {
            Some(existing) => Cow::Borrowed(existing),
            None => {
                let owned = request.sources.is_none().then(|| {
                    crate::codebase::ts_source::VisiblePathSnapshot::from_paths(
                        request.root,
                        request.visible_paths,
                    )
                    .source_store_for(request.root)
                });
                let store = request
                    .sources
                    .or(owned.as_deref())
                    .expect("source store available");
                Cow::Owned(GoModuleBoundaries::from_sources(
                    request.root,
                    &request.config.tests.go.modules,
                    request.visible_paths,
                    store,
                ))
            }
        };
        let roots = projects
            .iter()
            .map(|p| {
                p.scope
                    .as_deref()
                    .map(|s| normalize_path(&crate::config::resolve(request.root, Path::new(s))))
            })
            .collect();
        Self {
            state: Some((boundaries, roots)),
        }
    }

    pub(in crate::codebase::test_discovery) fn for_path(
        &self,
        path: &Path,
    ) -> Option<(PathBuf, Option<PathBuf>)> {
        let (boundaries, _) = self.state.as_ref()?;
        let normalized = normalize_path(path);
        let nearest = boundaries
            .nearest_manifest(&normalized)
            .map(Path::to_path_buf);
        Some((normalized, nearest))
    }

    pub(in crate::codebase::test_discovery) fn in_project(
        &self,
        file: Option<&(PathBuf, Option<PathBuf>)>,
        idx: usize,
    ) -> bool {
        let (Some((boundaries, roots)), Some((norm, nearest))) = (self.state.as_ref(), file) else {
            return true;
        };
        roots[idx]
            .as_deref()
            .is_none_or(|root| boundaries.owns_normalized_project(norm, nearest.as_deref(), root))
    }
}
