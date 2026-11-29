use super::facts::LangFactMap;
use super::jvm::{self, Syntax};
#[path = "java_http.rs"]
mod http;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_java_facts(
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
            extension: "java",
            package_pattern: java_package_re(),
            declaration_pattern: java_decl_re(),
            imports: extract_java_imports,
            routes: http::extract_http_routes,
            symbols: |_| None,
            subject: |source| super::correspondence_symbols::java(source).map(Box::new),
        },
    )
}

fn extract_java_imports(source: &str) -> Vec<String> {
    let mut values: Vec<String> = java_import_re()
        .captures_iter(source)
        .filter_map(|cap| {
            if cap.get(1).is_some() {
                return None;
            }
            let path = cap.get(2)?.as_str();
            if path.ends_with(".*") {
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

fn java_package_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*package\s+([A-Za-z_][\w.]*)\s*;").expect("pkg"))
}

fn java_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*import\s+(static\s+)?([A-Za-z_][\w.]*(?:\.\*)?)\s*;").expect("import")
    })
}

fn java_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\b(?:public|protected|private|abstract|final|sealed|static|\s)*\b(?:class|interface|enum|record)\s+([A-Za-z_][A-Za-z0-9_]*)",
        )
        .expect("decl")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "java_tests.rs"]
mod tests;
