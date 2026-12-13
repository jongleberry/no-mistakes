use super::{AnalysisSession, Path};
use crate::codebase::ts_source::{JsonLoadError, SourceStore};

impl AnalysisSession {
    pub(super) fn with_package_mode<T>(
        &self,
        path: &Path,
        source: &str,
        parse: impl FnOnce() -> T,
    ) -> T {
        let sources = self.source_store_for_path(path);
        with_commonjs_package_mode(&sources, path, source, parse)
    }
}

pub(crate) fn with_commonjs_package_mode<T>(
    sources: &SourceStore,
    path: &Path,
    source: &str,
    parse: impl FnOnce() -> T,
) -> T {
    // Only ambiguous .js inputs that can contain wrapper syntax need
    // package scope for this parse. Explicit .cjs mode comes from OXC.
    if path.extension().is_some_and(|ext| ext == "js")
        && (source.contains("return") || (source.contains("new") && source.contains("target")))
        && has_commonjs_package(sources, path)
    {
        crate::ast::with_top_level_return(path, parse)
    } else {
        parse()
    }
}

fn has_commonjs_package(sources: &SourceStore, path: &Path) -> bool {
    for dir in path.ancestors().skip(1) {
        if dir.file_name().is_some_and(|name| name == "node_modules") {
            return true;
        }
        match sources.parse_json_path(&dir.join("package.json")) {
            Ok(manifest) => {
                return manifest
                    .as_object()
                    .is_some_and(|object| match object.get("type") {
                        None => true,
                        Some(kind) => kind.as_str() == Some("commonjs"),
                    });
            }
            Err(JsonLoadError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    true
}
