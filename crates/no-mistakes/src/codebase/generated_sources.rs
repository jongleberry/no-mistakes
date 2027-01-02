use crate::codebase::rules::duplication::{is_generated_source, DuplicationLanguage};
use crate::config::v2::schema::GeneratedSourceConfig;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::{relative_slash_path, without_dot_slash};
use std::path::Path;

/// Compile one glob list from a validated `generatedSources` declaration.
pub(crate) fn compile_globset(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(without_dot_slash(pattern))
            .literal_separator(false)
            .build()
            .ok()?;
        builder.add(glob);
    }
    builder.build().ok()
}

/// Compiled matcher for all declared `generatedSources[].outputs` patterns.
#[derive(Default)]
pub(crate) struct DeclaredOutputs {
    outputs: Option<GlobSet>,
}

impl DeclaredOutputs {
    pub(crate) fn from_declarations(declarations: &[GeneratedSourceConfig]) -> Self {
        let mut builder = GlobSetBuilder::new();
        let mut any = false;
        for decl in declarations {
            for pattern in &decl.outputs {
                if let Ok(glob) = GlobBuilder::new(without_dot_slash(pattern))
                    .literal_separator(false)
                    .build()
                {
                    builder.add(glob);
                    any = true;
                }
            }
        }
        Self {
            outputs: any.then(|| builder.build().ok()).flatten(),
        }
    }

    pub(crate) fn matches(&self, root: &Path, path: &Path) -> bool {
        let Some(outputs) = &self.outputs else {
            return false;
        };
        path.strip_prefix(root)
            .is_ok_and(|_| outputs.is_match(relative_slash_path(root, path)))
    }
}

/// Returns whether `path` matches any declared `generatedSources[].outputs` pattern.
pub(crate) fn matches_declared_output(
    root: &Path,
    path: &Path,
    declarations: &[GeneratedSourceConfig],
) -> bool {
    if declarations.is_empty() {
        return false;
    }
    let rel = relative_slash_path(root, path);
    declarations
        .iter()
        .filter_map(|decl| compile_globset(&decl.outputs))
        .any(|set| set.is_match(&rel))
}

/// Returns whether `source` starts with a recognized generator header marker
/// for the language inferred from `path`.
pub(crate) fn has_generated_header_marker(path: &Path, source: &str) -> bool {
    let language = DuplicationLanguage::from_path(path).unwrap_or(DuplicationLanguage::JsTs);
    is_generated_source(language, source)
}

/// Returns whether `path` is generated because it matches a declared output
/// pattern or begins with a recognized generator header marker.
pub(crate) fn is_generated_file(
    root: &Path,
    path: &Path,
    source: Option<&str>,
    declarations: &[GeneratedSourceConfig],
) -> bool {
    matches_declared_output(root, path, declarations)
        || source.is_some_and(|src| has_generated_header_marker(path, src))
}
