use super::*;

pub(super) fn resolve_use(
    path: &[String],
    file: &Path,
    owner: &Path,
    parents: &FxHashMap<PathBuf, Vec<&Path>>,
    crate_names: &FxHashMap<&str, Vec<&Path>>,
    files: &PathSet,
) -> Option<PathBuf> {
    let (head, rest) = path.split_first()?;
    let base = match head.as_str() {
        "super" => {
            let [parent] = parents.get(file)?.as_slice() else {
                return None;
            };
            let base = parent.parent()?;
            let stem = parent.file_stem()?.to_str()?;
            let module_directory = if matches!(stem, "lib" | "main" | "mod") {
                base.to_path_buf()
            } else {
                base.join(stem)
            };
            return longest_module(&module_directory, rest, files)
                .or_else(|| Some(parent.to_path_buf()));
        }
        "self" => file.parent()?.join(file.file_stem()?),
        "crate" if !file.starts_with(owner.join("tests")) => owner.join("src"),
        external => {
            let [target] = crate_names.get(external)?.as_slice() else {
                return None;
            };
            target.join("src")
        }
    };
    longest_module(&base, rest, files).or_else(|| module_file(&base.join("lib"), files))
}

fn longest_module(base: &Path, path: &[String], files: &PathSet) -> Option<PathBuf> {
    (1..=path.len()).rev().find_map(|count| {
        let candidate = path[..count]
            .iter()
            .fold(base.to_path_buf(), |dir, part| dir.join(part));
        module_file(&candidate, files)
    })
}

pub(super) fn module_file(path: &Path, files: &PathSet) -> Option<PathBuf> {
    [path.with_extension("rs"), path.join("mod.rs")]
        .into_iter()
        .find(|file| files.contains(file))
}
