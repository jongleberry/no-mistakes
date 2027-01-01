use super::super::raw_package_name;
use crate::codebase::ts_symbols::{ExportKind, FileSymbols};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_invocation::RepoPath;
use std::ffi::OsStr;
use std::path::Path;

/// An entrypoint argument also takes package names. Unless a missing name is
/// absolute or starts with `.`, it needs an extension — plus a `/` or one of
/// these extensions — to count as a path rather than a package.
const PATH_EXTENSIONS: &[&str] = &[
    "cjs", "cs", "csproj", "css", "cts", "dart", "ex", "exs", "go", "graphql", "html", "java",
    "js", "json", "jsx", "kt", "kts", "md", "mjs", "mts", "php", "py", "rb", "rs", "scss", "sh",
    "sql", "svg", "swift", "tf", "toml", "ts", "tsx", "vue", "yaml", "yml",
];

pub(crate) fn may_export(symbols: &FileSymbols, file: &Path, name: &str) -> bool {
    let is_default = name == "default";
    let exported = symbols.exports.iter().any(|export| match export.kind {
        ExportKind::Default => is_default,
        // `export *` forwards every name but `default`; `require()` forwards all.
        _ if export.name == "*" => !is_default || export.is_require,
        _ => export.name == name,
    });
    let extension = file.extension().and_then(OsStr::to_str);
    let common_js = matches!(extension, Some("js" | "cjs" | "cts"));
    let cjs_start = symbols
        .exports
        .len()
        .saturating_sub(symbols.commonjs_exports);
    let cjs_root = symbols.exports[cjs_start..]
        .iter()
        .any(|export| matches!(export.kind, ExportKind::Default));
    exported || symbols.incomplete_cjs_exports || cjs_root || (is_default && common_js)
}

pub(super) fn looks_like_path(raw: &Path, workspace: &IndexedWorkspaceMap) -> bool {
    let text = RepoPath::slash_portable_cow(raw);
    if text.starts_with('.') || raw.is_absolute() {
        return true;
    }
    let Some(extension) = raw.extension().and_then(OsStr::to_str) else {
        return false;
    };
    // Domain-prefixed Go modules such as `github.com/nats-io/nats.go` or `gopkg.in/yaml.v3`.
    let host = text
        .split_once('/')
        .is_some_and(|(first, _)| first.contains('.'));
    if host && (extension == "go" || !PATH_EXTENSIONS.contains(&extension)) {
        return false;
    }
    let has_slash = text.contains('/');
    (has_slash || PATH_EXTENSIONS.contains(&extension))
        && !raw_package_name(&text).is_some_and(|name| is_declared_package(&name, workspace))
}

fn is_declared_package(name: &str, workspace: &IndexedWorkspaceMap) -> bool {
    workspace.root_dependency_names().contains(name)
        || workspace.package_by_name(name).is_some()
        || workspace.manifest_dirs.iter().any(|directory| {
            workspace
                .manifest_dependency_names(&directory.join("package.json"))
                .is_some_and(|names| names.iter().any(|dependency| dependency == name))
        })
}

impl super::MissingArgument {
    pub(super) fn history_warning(
        &self,
        warned: &std::collections::HashMap<std::path::PathBuf, &'static str>,
    ) -> Option<(&std::path::PathBuf, &'static str)> {
        use crate::codebase::missing_paths::DELETED_EARLIER_FILE;
        self.candidates
            .iter()
            .find_map(|path| {
                warned
                    .get(path)
                    .filter(|detail| **detail == DELETED_EARLIER_FILE)
                    .map(|detail| (path, *detail))
            })
            .or_else(|| {
                let root_candidate = self.candidates.first()?;
                warned
                    .get(root_candidate)
                    .map(|detail| (root_candidate, *detail))
            })
    }
}
