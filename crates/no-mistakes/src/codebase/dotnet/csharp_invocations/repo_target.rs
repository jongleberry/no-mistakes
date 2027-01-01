use super::resolve::FileResolveCtx;
use super::resolve_helpers::{split_ns_export, TargetPair};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;
use std::sync::Arc;
impl FileResolveCtx<'_> {
    pub(super) fn repo_target(&self, target_file: &Path, scope: &str) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if target_file == self.file.path.as_path() {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: Arc::from(target_file),
                    scope: Arc::from(scope),
                },
                Some(pair),
            )
        } else {
            let (specifier, export_path) = split_ns_export(scope);
            (
                ResolvedCallTarget::ModuleExport {
                    specifier: Arc::from(specifier),
                    export_path: Arc::from(export_path),
                    repository_target: Some(Box::new((Arc::from(target_file), Arc::from(scope)))),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
