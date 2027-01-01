use no_mistakes_core::codebase::ts_resolver::{
    emitted_fallback_candidates, emitted_source_candidates, normalize_path, EXTENSIONS,
};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// A repository folder or file named by configuration, with `./src` and `src/`
/// both meaning `src`.
pub(super) fn build_path(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .filter(|&&part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    RepoPath::slash_portable_display(&normalize_path(Path::new(&joined)))
}

/// Preserve the directory/wildcard spelling, allowing an extension on files.
/// Exact aliases may also name the directory's index file.
pub(super) fn target_matches(expected: &str, target: &str) -> bool {
    if target == expected {
        return true;
    }
    let Some(suffix) = target.strip_prefix(expected) else {
        return false;
    };
    let extension = suffix.strip_prefix('.').or_else(|| {
        (!expected.contains('*'))
            .then(|| suffix.strip_prefix("/index."))
            .flatten()
    });
    extension
        .is_some_and(|extension| !extension.is_empty() && !extension.contains(['/', '\\', '*']))
        && (!expected.contains('*') || expected.ends_with('*'))
}

/// The bare prefix names an entry into its folder: the folder by the rules of
/// `target_matches`, or any file below it.
pub(super) fn bare_target_matches(folder: &str, target: &str) -> bool {
    if target_matches(folder, target) {
        return true;
    }
    let below = folder.is_empty()
        || target
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'));
    below && !target.contains('*')
}

/// Whether TypeScript can find something at `target`, the repository path of a
/// `paths` target that matches `expected`.
pub(super) fn target_exists(root: &Path, expected: &str, bare: bool, target: &str) -> bool {
    if let Some((directory, _)) = target.split_once('*') {
        return no_mistakes_core::config::resolve(root, Path::new(directory.trim_end_matches('/')))
            .is_dir();
    }
    let path = no_mistakes_core::config::resolve(root, Path::new(target));
    // The expected path, or for a bare alias anything below it, may be a folder.
    // A folder name may contain a dot, so the spelling alone does not decide.
    let may_be_folder = target == expected
        || bare
            && target
                .strip_prefix(expected)
                .is_some_and(|rest| rest.starts_with('/'));
    // TypeScript does not load a file that has no extension.
    let is_module_file = path.is_file() && path.extension().is_some();
    is_module_file
        || may_be_folder && path.is_dir()
        || has_emitted_source(&path)
        || EXTENSIONS.iter().any(|extension| {
            // Appended to the whole name: `client.v2` is found as `client.v2.ts`.
            let mut file = path.clone().into_os_string();
            file.push(extension);
            Path::new(&file).is_file()
        })
}

/// TypeScript finds the source of an emitted name: `client.ts` for `client.js`.
fn has_emitted_source(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    emitted_source_candidates(extension)
        .iter()
        .chain(emitted_fallback_candidates(extension))
        .any(|source| {
            path.with_extension(source.trim_start_matches('.'))
                .is_file()
        })
}
