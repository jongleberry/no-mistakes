use super::{relative_path, NativeFallbackScope};
use crate::tests::configured_plan::native_fallback_lang::owning_root;
use std::path::Path;

// Rails renders ERB by convention and injects helpers into the view context.
// A test importing a helper directly says nothing about tests rendering it.
pub(super) fn render_input(scope: NativeFallbackScope<'_>, file: &Path) -> bool {
    let Some(owner) = owning_root(scope.framework, scope.root, scope.config, file) else {
        return false;
    };
    let path = relative_path(&scope.root.join(owner), file);
    let path = Path::new(&path);
    (path.starts_with("app/views") && path.extension().is_some_and(|ext| ext == "erb"))
        || (path.starts_with("app/helpers") && path.extension().is_some_and(|ext| ext == "rb"))
}
