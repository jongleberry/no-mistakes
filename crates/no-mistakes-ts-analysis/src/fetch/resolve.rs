use std::path::{Path, PathBuf};

pub fn resolve_import(current_file: &Path, specifier: &str) -> Option<PathBuf> {
    resolve_import_inner(current_file, specifier, None)
}

pub fn resolve_import_from_visible(
    current_file: &Path,
    specifier: &str,
    visible_files: &crate::fx::PathSet,
) -> Option<PathBuf> {
    resolve_import_inner(current_file, specifier, Some(visible_files))
}

/// The files this analysis can read, in the order TypeScript looks for them.
const RUNTIME_EXTENSIONS: [&str; 4] = ["ts", "tsx", "js", "jsx"];

fn resolve_import_inner(
    current_file: &Path,
    specifier: &str,
    visible_files: Option<&crate::fx::PathSet>,
) -> Option<PathBuf> {
    if !specifier.starts_with('.') {
        return None;
    }
    let joined = current_file.parent()?.join(specifier);
    let extension = joined.extension().and_then(|extension| extension.to_str());
    let found = if is_visible_file(&joined, visible_files) {
        let readable = extension.is_some_and(|it| RUNTIME_EXTENSIONS.contains(&it));
        readable.then_some(joined)
    } else {
        // `./`, `..` and `./ui/` name a folder, never a file beside it.
        let folder = matches!(specifier.rsplit('/').next(), Some("" | "." | ".."));
        let files = (!folder).then(|| file_candidates(&joined, extension));
        let index = RUNTIME_EXTENSIONS.map(|extension| joined.join(format!("index.{extension}")));
        let mut candidates = files.into_iter().flatten().chain(index);
        candidates.find(|path| is_visible_file(path, visible_files))
    };
    found.map(|path| crate::ts_resolver::normalize_path(&path))
}

/// The files that `joined` can name. Only an emitted `.js` or `.jsx` is
/// replaced: any other dotted part, as in `./Button.client`, is in the name.
fn file_candidates(joined: &Path, extension: Option<&str>) -> Vec<PathBuf> {
    let sources: &[&str] = match extension {
        Some("js") => &["ts", "tsx", "jsx"],
        Some("jsx") => &["tsx", "ts"],
        _ => &[],
    };
    let replaced = sources.iter().map(|source| joined.with_extension(source));
    let appended = RUNTIME_EXTENSIONS.iter().map(|extension| {
        let mut name = joined.as_os_str().to_os_string();
        name.push(".");
        name.push(extension);
        PathBuf::from(name)
    });
    replaced.chain(appended).collect()
}

fn is_visible_file(path: &Path, visible_files: Option<&crate::fx::PathSet>) -> bool {
    visible_files.map_or_else(
        || path.is_file(),
        |visible| visible.contains(&crate::ts_resolver::normalize_path(path)),
    )
}

pub fn relative_string(root: &Path, path: &Path) -> String {
    no_mistakes_invocation::RepoPath::relative_os_display(root, path)
}

pub fn is_client_route_file(path: &Path) -> anyhow::Result<bool> {
    is_client_route_file_with_sources(path, None)
}

pub fn is_client_route_file_with_sources(
    path: &Path,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> anyhow::Result<bool> {
    use no_mistakes_ts_facts::ast;

    if !path.exists() {
        return Ok(false);
    }

    let source = crate::source_access::read_prepared_or_open(sources, path)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    ast::with_program(path, &source, |program, _| {
        program
            .directives
            .iter()
            .any(|directive| directive.directive == "use client")
    })
}
