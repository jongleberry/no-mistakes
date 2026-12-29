//! Target-scoped filtering for unsupported or unresolved JSDoc type imports.
use super::{QueryDiagnostics, QueryIncompleteFile, Reason};
use crate::codebase::dependencies::graph::SymbolIndex;
use crate::codebase::queries::shared::rel_str;
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;

const EXTENSIONS: &[&str] = &[
    ".d.mts", ".d.cts", ".d.ts", ".mts", ".cts", ".mjs", ".cjs", ".tsx", ".jsx", ".ts", ".js",
];

/// Whether a JSDoc import gap in `importer` could reference `target`.
/// Unsupported syntax (`specifier: None`) and non-relative project specifiers
/// stay conservative. Relative specifiers compare stems after extension swap.
pub(crate) fn jsdoc_gap_may_name_target(
    importer: &Path,
    specifier: Option<&str>,
    target: &Path,
) -> bool {
    if importer == target {
        return false;
    }
    let Some(spec) = specifier else {
        return true;
    };
    let path_part = spec.split(['?', '#']).next().unwrap_or(spec);
    if !path_part.starts_with("./") && !path_part.starts_with("../") {
        return true;
    }
    let candidate = normalize_path(&importer.parent().unwrap_or(importer).join(path_part));
    let target = normalize_path(target);
    let cand_stem = strip_ts_js_ext(&candidate);
    let target_stem = strip_ts_js_ext(&target);
    cand_stem == target_stem || candidate.join("index") == target_stem
}

fn strip_ts_js_ext(path: &Path) -> std::path::PathBuf {
    let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) else {
        return path.to_path_buf();
    };
    for ext in EXTENSIONS {
        if let Some(stem) = name.strip_suffix(ext) {
            return path.with_file_name(stem);
        }
    }
    path.to_path_buf()
}

impl QueryDiagnostics {
    /// Record JSDoc gaps from `index` whose specifier could name `target`.
    pub(crate) fn record_jsdoc_gaps(&mut self, index: &SymbolIndex, target: &Path, root: &Path) {
        for gap in &index.jsdoc_gaps {
            if !jsdoc_gap_may_name_target(&gap.file, gap.specifier.as_deref(), target) {
                continue;
            }
            let rel = rel_str(&gap.file, root);
            if self.incomplete_files.iter().any(|entry| entry.file == rel) {
                continue;
            }
            self.incomplete_files.push(QueryIncompleteFile {
                file: rel,
                reason: Reason::JsdocImport,
                message: gap.message.clone(),
            });
        }
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = !self.incomplete_files.is_empty();
    }
}
