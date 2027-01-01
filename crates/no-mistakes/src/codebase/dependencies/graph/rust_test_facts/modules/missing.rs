use super::files;
use crate::codebase::dependencies::graph::rust_test_facts::syntax;
use crate::fx::PathSet;
use std::path::Path;

/// Keep absent inputs for deletion and rename plans without parsing them.
pub(in super::super) fn record_missing(
    file: &Path,
    declaration: &syntax::Module,
    directory_owned: bool,
    inventory: &PathSet,
    inputs: &mut PathSet,
) {
    let Some(base) = files::module_directory(file, declaration, directory_owned) else {
        return;
    };
    if declaration.path.is_none() {
        let paths = files::ordinary_paths(&base, declaration);
        if paths.iter().all(|path| !inventory.contains(path)) {
            inputs.extend(paths);
        }
    }
    let conditional = declaration
        .conditional_paths
        .iter()
        .filter_map(|(path, test_only)| (!test_only).then_some(path));
    for path in declaration.path.iter().chain(conditional) {
        if let Some(target) =
            files::explicit_mod_path(file, !declaration.scope.is_empty(), &base, path)
        {
            inputs.insert(target);
        }
    }
}
