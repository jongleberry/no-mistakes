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

pub(super) fn append_setup_dependency(
    options: &mut Options,
    dependency: super::VitestSetupDependency,
) {
    let mut setups = vec![dependency];
    setups.extend(options.setup_files.take().unwrap_or_default());
    options.setup_files = Some(setups);
}
