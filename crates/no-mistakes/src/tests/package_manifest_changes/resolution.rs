use super::PackageManifestAnalysis;
use crate::codebase::ts_resolver::{ImportResolutionCache, ScopedImportResolver, TsConfigCatalog};
use crate::tests::prepared_plan::{LockfileChangedPackage, ResolutionChange};
use std::borrow::Cow;

impl PackageManifestAnalysis {
    pub(super) fn seed_consumers(&mut self, name: &str, file: &str) {
        self.resolution_seeds.push(LockfileChangedPackage {
            package_name: name.to_owned(),
            lockfile_rel: file.to_owned(),
            // Unlike a dependency bump, an entry change affects importers outside its owner.
            manifest_scope: Vec::new(),
            // The manifest warning already covers imports lost during resolution.
            resolution_change: ResolutionChange::Named,
            warn_if_untraceable: false,
        });
    }

    pub(super) fn seed_directory(&mut self, manifest: &std::path::Path, file: &str) {
        self.directory_cache.get_or_insert_with(|| {
            std::sync::Arc::new(ImportResolutionCache::sharing_exact_scopes())
        });
        let dir = manifest.parent().expect("manifest has a parent");
        self.resolution_seeds.push(LockfileChangedPackage {
            package_name: file.to_owned(),
            lockfile_rel: file.to_owned(),
            manifest_scope: Vec::new(),
            resolution_change: ResolutionChange::Directory(dir.to_owned()),
            warn_if_untraceable: false,
        });
    }

    /// Release visibility-dependent results while preserving catalog selections.
    pub(in crate::tests) fn clear_resolutions(&self) {
        if let Some(cache) = &self.directory_cache {
            cache.clear();
        }
    }

    pub(in crate::tests) fn directory_resolver<'a>(
        &'a self,
        catalog: &'a TsConfigCatalog,
    ) -> Option<ScopedImportResolver<'a>> {
        self.directory_cache
            .as_deref()
            .map(|cache| ScopedImportResolver::unbounded(catalog).with_shared_cache(cache))
    }

    pub(in crate::tests) fn with_resolution_seeds<'a>(
        &'a self,
        packages: &'a [LockfileChangedPackage],
    ) -> Cow<'a, [LockfileChangedPackage]> {
        if self.resolution_seeds.is_empty() {
            return Cow::Borrowed(packages);
        }
        Cow::Owned([packages, &self.resolution_seeds].concat())
    }
}
