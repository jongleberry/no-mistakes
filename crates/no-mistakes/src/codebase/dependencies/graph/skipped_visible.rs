/// Lazily composed union of the normalized ordinary visible set and the
/// normalized skipped-candidate set, avoiding a repository-sized clone or
/// second normalization pass when building the skipped resolution tier.
struct UnionVisible {
    base: std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>,
    extra: std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>,
    identity: crate::codebase::ts_resolver::VisibleScopeIdentity,
    len: usize,
}

impl UnionVisible {
    fn new(
        base: std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>,
        extra: std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>,
    ) -> Self {
        let mut extra_unique = 0usize;
        extra.visit_visible(&mut |path| {
            if !base.contains_visible(path) {
                extra_unique += 1;
            }
        });
        Self {
            len: base.visible_len() + extra_unique,
            base,
            extra,
            identity: crate::codebase::ts_resolver::VisibleScopeIdentity::new(),
        }
    }
}

impl crate::codebase::ts_resolver::VisiblePathLookup for UnionVisible {
    fn contains_visible(&self, path: &Path) -> bool {
        self.base.contains_visible(path) || self.extra.contains_visible(path)
    }

    fn visible_len(&self) -> usize {
        self.len
    }

    fn visit_visible(&self, visit: &mut dyn FnMut(&Path)) {
        self.base.visit_visible(visit);
        self.extra.visit_visible(&mut |path| {
            if !self.base.contains_visible(path) {
                visit(path);
            }
        });
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        let mut paths = Vec::with_capacity(self.len);
        self.visit_visible(&mut |path| paths.push(path.to_path_buf()));
        crate::codebase::ts_source::sort_os_str_paths(&mut paths);
        paths.dedup();
        paths
    }

    fn scope_identity(&self) -> Option<crate::codebase::ts_resolver::VisibleScopeIdentity> {
        Some(self.identity.clone())
    }

    fn visible_alias(&self, path: &Path) -> Option<PathBuf> {
        self.base
            .visible_alias(path)
            .or_else(|| self.extra.visible_alias(path))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_visible_tests.rs"]
mod visible_tests;
