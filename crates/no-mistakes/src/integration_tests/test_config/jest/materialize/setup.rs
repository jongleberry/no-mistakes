use super::{expand_root_dir_in_value, ImportResolution, Path, VitestSetupDependency};

pub(in super::super) fn normalize_and_resolve_setup(
    setup: &mut VitestSetupDependency,
    base: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
) {
    if let Some(specifier) = setup.specifier.as_mut() {
        *specifier = expand_setup_specifier(specifier, base);
    }
    crate::integration_tests::resolve_setup_dependencies(
        std::iter::once(setup),
        base,
        root,
        resolver,
    );
}

pub(super) fn expand_setup_specifier(specifier: &str, root_dir: &Path) -> String {
    if let Some(rest) = specifier.strip_prefix("<rootDir>/") {
        if rest.starts_with("../") || rest.starts_with("./") {
            return rest.to_string();
        }
        return format!("./{rest}");
    }
    if specifier.contains("<rootDir>") {
        return expand_root_dir_in_value(specifier, root_dir);
    }
    specifier.to_string()
}
