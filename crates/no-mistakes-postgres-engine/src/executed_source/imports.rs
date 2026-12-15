use super::ExecutedPostgresResolvedImport;
use anyhow::{bail, Result};
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

fn resolve_supplied_relative(
    from: &Path,
    specifier: &str,
    supplied: &crate::fx::PathSet,
) -> Option<PathBuf> {
    let base = no_mistakes_rule_kernel::paths::normalize_path(&RepoPath::resolve_native_path(
        from.parent()?,
        Path::new(specifier),
    ));
    if let Some(extension) = base.extension().and_then(|value| value.to_str()) {
        let source_extensions: &[&str] = match extension {
            "js" => &["ts", "tsx"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            _ => &[],
        };
        if let Some(source) = source_extensions
            .iter()
            .map(|extension| base.with_extension(extension))
            .find(|path| supplied.contains(path))
        {
            return Some(source);
        }
        if supplied.contains(&base) {
            return Some(base);
        }
        return (extension == "js")
            .then(|| base.with_extension("jsx"))
            .filter(|path| supplied.contains(path));
    }
    if supplied.contains(&base) {
        return Some(base);
    }
    for extension in [".mts", ".ts", ".tsx", ".mjs", ".js", ".jsx", ".cjs", ".cts"] {
        let mut candidate = base.as_os_str().to_os_string();
        candidate.push(extension);
        let candidate = PathBuf::from(candidate);
        if supplied.contains(&candidate) {
            return Some(candidate);
        }
    }
    for extension in [".mts", ".ts", ".tsx", ".mjs", ".js", ".jsx", ".cjs", ".cts"] {
        let candidate =
            RepoPath::resolve_native_path(&base, Path::new(&format!("index{extension}")));
        if supplied.contains(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn resolver<T>(
    entries: &[(PathBuf, T)],
    imports: &[ExecutedPostgresResolvedImport],
) -> Result<impl Fn(&str, &Path) -> Option<PathBuf>> {
    let count = entries.len();
    let supplied = entries
        .iter()
        .map(|(path, _)| no_mistakes_rule_kernel::paths::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    if supplied.len() != count {
        bail!("resolveImports requires distinct supplied fileName values");
    }
    let mut resolved = crate::fx::FxHashMap::default();
    for import in imports {
        let from =
            no_mistakes_rule_kernel::paths::normalize_path(Path::new(&import.from_file_name));
        let to = no_mistakes_rule_kernel::paths::normalize_path(Path::new(&import.to_file_name));
        if !supplied.contains(&from) || !supplied.contains(&to) {
            bail!("resolvedImports edge must name supplied source files");
        }
        let key = (from, import.specifier.clone());
        if resolved.insert(key, to).is_some() {
            bail!("duplicate resolvedImports edge");
        }
    }
    Ok(move |specifier: &str, from: &Path| {
        if let Some(target) = resolved.get(&(from.to_path_buf(), specifier.to_string())) {
            return Some(target.clone());
        }
        if !specifier.starts_with('.') {
            return None;
        }
        resolve_supplied_relative(from, specifier, &supplied)
    })
}

#[cfg(test)]
mod tests;
