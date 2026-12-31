use super::resolve::FileResolveCtx;
use super::resolve_helpers::{split_ns_export, TargetPair};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;
impl FileResolveCtx<'_> {
    pub(super) fn repo_target(&self, target_file: &Path, scope: &str) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if target_file == self.file.path.as_path() {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: target_file.to_path_buf(),
                    scope: scope.to_string(),
                },
                Some(pair),
            )
        } else {
            let (specifier, export_path) = split_ns_export(scope);
            (
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: Some(pair.clone()),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
