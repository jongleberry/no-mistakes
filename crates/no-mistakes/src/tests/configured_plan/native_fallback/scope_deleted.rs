use super::super::{framework_name, relative_path};
use crate::tests::{TestFramework as F, Warning};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(in crate::tests) const UNTRACED_DELETED_FILE_WARNING: &str = "untraced-deleted-file";

pub(in crate::tests) fn untraced_deleted_file_warning(
    framework: F,
    root: &Path,
    path: &Path,
) -> Warning {
    let (name, file) = (framework_name(framework), relative_path(root, path));
    let message = format!("File `{file}` was deleted; {name} users of it could not be determined.");
    Warning {
        r#type: UNTRACED_DELETED_FILE_WARNING.into(),
        message,
        file,
        line: None,
    }
}

pub(in crate::tests) fn untraced_deleted_warnings(
    framework: F,
    root: &Path,
    untraced: &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    deleted_files: &[PathBuf],
) -> Vec<Warning> {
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
