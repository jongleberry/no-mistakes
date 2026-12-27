//! Exclude only isolated runTest helpers. Another statement can attach the
//! function to a case, manufacture a subclass or expose a mixin indirectly.
use super::{read_frontend_source, Bases, SourceStore, Stmt};
use std::path::Path;

impl Bases {
    pub(in super::super) fn isolated_run_test(
        &self,
        sources: &SourceStore,
        path: &Path,
        body: &[Stmt],
    ) -> bool {
        let [Stmt::ImportFrom(import)] = body else {
            return plain_function(body);
        };
        // Even a lone import can re-export a TestCase under this name.
        let [alias] = import.names.as_slice() else {
            return false;
        };
        if alias.name.as_str() != "runTest" || alias.asname.is_some() {
            return false;
        }
        import
            .module
            .as_ref()
            .and_then(|module| self.provider(sources, path, import.level, module.as_str()))
            .and_then(|file| {
                let text = read_frontend_source(&file, sources).ok()?;
                sources.python_module(&file, &text).ok()
            })
            .is_some_and(|tree| plain_function(&tree.body))
    }
}

// Decorators, defaults and annotations can execute at definition time.
// The body of an uncalled function cannot change the module during collection.
fn plain_function(body: &[Stmt]) -> bool {
    matches!(body, [Stmt::FunctionDef(function)]
        if function.name.as_str() == "runTest"
            && function.decorator_list.is_empty()
            && function.type_params.is_none()
            && function.returns.is_none()
            && function.parameters.is_empty())
}
