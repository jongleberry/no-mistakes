use super::resolve::{RustCallIndex, TargetPair};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

impl RustCallIndex<'_> {
    pub(super) fn make_repo_target(
        &self,
        origin: &Path,
        target_file: &Path,
        scope: &str,
    ) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if origin == target_file {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: target_file.to_path_buf(),
                    scope: scope.to_string(),
                },
                Some(pair),
            )
        } else {
            let specifier = self
                .file_crate
                .get(target_file)
                .map(|(name, _)| name.clone())
                .unwrap_or_else(|| "crate".to_string());
            (
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path: scope.to_string(),
                    repository_target: Some(pair.clone()),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
