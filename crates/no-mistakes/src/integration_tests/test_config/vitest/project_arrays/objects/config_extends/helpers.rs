use super::{Options, Path};

pub(super) fn normalize_inherited_root(inherited: &mut Options, path: &Path) {
    let Some(root) = inherited.root.as_deref() else {
        return;
    };
    if !root.is_absolute() {
        inherited.root = Some(crate::codebase::ts_resolver::normalize_path(
            &path.parent().unwrap_or(Path::new(".")).join(root),
        ));
    }
}
