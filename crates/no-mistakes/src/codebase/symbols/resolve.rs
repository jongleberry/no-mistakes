fn resolve_root(arg: Option<&Path>, cwd: &Path) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&crate::cli::resolve_optional_root(arg, cwd))
}

/// Resolve each input file path against `--root` first, falling back to cwd.
#[inline(never)]
fn resolve_input_files(files: &[PathBuf], root: &Path, cwd: &Path) -> Vec<PathBuf> {
    files
        .iter()
        .map(|f| {
            if f.is_absolute() {
                f.clone()
            } else {
                let from_root = crate::config::resolve(root, f);
                if from_root.exists() {
                    from_root
                } else {
                    cwd.join(f)
                }
            }
        })
        .collect()
}
