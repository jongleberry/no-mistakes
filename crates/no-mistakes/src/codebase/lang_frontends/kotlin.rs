use super::facts::LangFactMap;
use super::jvm::{self, Syntax};
use super::source_text::SourceLanguage;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "kotlin_http_tests.rs"]
mod http_tests;
#[path = "kotlin_symbols.rs"]
mod symbols;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_kotlin_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    jvm::collect(
        root,
        all_files,
        packages,
        sources,
        Syntax {
            language: SourceLanguage::Kotlin,
            extension: "kt",
            package_pattern: kotlin_package_re(),
            declaration_pattern: kotlin_decl_re(),
            imports: extract_kotlin_imports,
        },
    )
}

fn extract_kotlin_imports(source: &str) -> Vec<String> {
    let mut values: Vec<String> = kotlin_import_re()
        .captures_iter(source)
        .filter_map(|cap| {
            let path = &cap[1];
            if path.ends_with(".*") || path.ends_with('.') || path.contains('*') {
                None
            } else {
                Some(path.to_string())
            }
        })
        .collect();
    values.sort();
    values.dedup();
    values
}

fn kotlin_package_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*package\s+([A-Za-z_][\w.]*)\s*;?").expect("pkg"))
}

fn kotlin_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*import\s+([A-Za-z_][\w.]*(?:\.\*)?)(?:\s+as\s+[A-Za-z_][\w]*)?\s*;?")
            .expect("import")
    })
}

fn kotlin_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\b(?:(?:public|private|protected|internal|open|abstract|final|sealed|data|enum|annotation|inner|value|fun)\s+)*\b(?:class|interface|object)\s+([A-Za-z_][A-Za-z0-9_]*)",
        )
        .expect("decl")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "kotlin_tests.rs"]
mod tests;

pub(super) fn collect_correspondence_symbols(source: &str) -> Option<super::facts::KotlinSymbols> {
    symbols::collect(source)
}

pub(super) fn collect_correspondence_symbols_from_root(
    root: tree_sitter::Node<'_>,
    source: &str,
) -> super::facts::KotlinSymbols {
    symbols::collect_symbols(root, source)
}
