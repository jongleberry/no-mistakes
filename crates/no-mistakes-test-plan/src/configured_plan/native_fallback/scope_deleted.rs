use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::plan_config::framework_name;
use no_mistakes_core::tests::plan_config::UNTRACED_DELETED_FILE_WARNING;
use no_mistakes_core::tests::TestFramework as F;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub fn untraced_deleted_file_warning(
    framework: F,
    root: &Path,
    path: &Path,
) -> no_mistakes_core::tests::Warning {
    let name = framework_name(framework);
    let file = relative_path(root, path);
    no_mistakes_core::tests::Warning {
        r#type: UNTRACED_DELETED_FILE_WARNING.to_string(),
        message: format!("File `{file}` was deleted; {name} users of it could not be determined."),
        file,
        line: None,
    }
}

pub fn untraced_deleted_warnings(
    framework: F,
    root: &Path,
    untraced: &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    deleted_files: &[PathBuf],
) -> Vec<no_mistakes_core::tests::Warning> {
    if deleted_files.is_empty() {
        return Vec::new();
    }
    let deleted: HashSet<&Path> = deleted_files.iter().map(PathBuf::as_path).collect();
    untraced
        .keys()
        .filter(|path| deleted.contains(path.as_path()))
        .map(|path| untraced_deleted_file_warning(framework, root, path))
        .collect()
}
