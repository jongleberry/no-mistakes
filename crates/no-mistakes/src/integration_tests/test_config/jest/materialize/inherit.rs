pub(super) fn inherit_root_options(
    child: &mut JestRawOptions,
    parent: &JestRawOptions,
    parent_path: &Path,
    parent_root_dir: &Path,
) {
    if matches!(child.module_extensions, ModuleExtensions::Inherit) {
        child.module_extensions = parent.module_extensions.clone();
    }
    child
        .imported_configs
        .extend(parent.imported_configs.iter().cloned());
    for setup in &parent.global_setup {
        let mut inherited = setup.clone();
        inherited.resolution_base = parent_root_dir.to_path_buf();
        if let Some(specifier) = inherited.specifier.as_mut() {
            *specifier = expand_setup_specifier(specifier, parent_root_dir);
        }
        child.global_setup.push(inherited);
    }
    if child.deadlines.case.is_none() {
        if let Some(mut case) = parent.deadlines.case.clone() {
            case.inherited_through.push(DeadlineInheritance {
                path: parent_path.to_path_buf(),
                project: parent.display_name.clone(),
            });
            child.deadlines.case = Some(case);
        }
    }
}
