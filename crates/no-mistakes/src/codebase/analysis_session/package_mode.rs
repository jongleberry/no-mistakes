use super::{AnalysisSession, Path};
use crate::codebase::ts_source::JsonLoadError;

impl AnalysisSession {
    pub(super) fn with_package_mode<T>(
        &self,
        path: &Path,
        source: &str,
        parse: impl FnOnce() -> T,
    ) -> T {
        // Only ambiguous .js inputs that can contain wrapper syntax need
        // package scope for this parse. Explicit .cjs mode comes from OXC.
        if path.extension().is_some_and(|ext| ext == "js")
            && (source.contains("return") || (source.contains("new") && source.contains("target")))
            && self.has_commonjs_package(path)
        {
            crate::ast::with_top_level_return(path, parse)
        } else {
            parse()
        }
    }

    fn has_commonjs_package(&self, path: &Path) -> bool {
        let sources = self.source_store_for_path(path);
        for dir in path.ancestors().skip(1) {
            if dir.file_name().is_some_and(|name| name == "node_modules") {
                break;
            }
            match sources.parse_json_path(&dir.join("package.json")) {
                Ok(manifest) => {
                    return manifest.get("type").and_then(|kind| kind.as_str()) == Some("commonjs")
                }
                Err(JsonLoadError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => break,
            }
        }
        false
    }
}
