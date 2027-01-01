use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::http_clients::{self, code_captures};
use super::strip::strip_comments_keep_strings_go;
#[path = "go_asynq.rs"]
mod asynq;
#[path = "go_declarations.rs"]
mod declarations;
#[path = "go_embed.rs"]
mod embed;
#[path = "go_http.rs"]
mod http;
#[path = "go_module_owner.rs"]
mod module_owner;
#[path = "go_module_paths.rs"]
mod module_paths;
#[path = "go_reads.rs"]
mod reads;
pub use module_owner::GoModuleBoundaries;
pub use module_paths::folder_import_path;
use module_paths::{folder_only_modules, go_import_path};
use module_paths::{vendored_module, vendored_modules};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[path = "go_build.rs"]
pub(super) mod build;

fn parse_go_file(
    path: &Path,
    roots: &[PathBuf],
    modules: &[String],
    manifests: &HashMap<PathBuf, Option<String>>,
    repository: &Path,
    source: &str,
    http_summaries: Option<&dashmap::DashMap<PathBuf, http::GoFileHttpSummary>>,
) -> LangFileFacts {
    let text = strip_comments_keep_strings_go(source);
    let in_code = http_clients::go_in_code(&text);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, modules);
    let module =
        vendored_module(path, repository).or_else(|| go_import_path(path, roots, manifests));
    let declaration_lines = declarations::extract_go_declarations(&symbols);
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    #[cfg(any(test, feature = "test-support"))]
    crate::ast::record_parse_path(path);
    let parsed_go = http::parse_go(source);
    let reads = reads::extract(path, parsed_go.as_ref(), source);
    let (routes, summary) = parsed_go
        .as_ref()
        .map(|tree| http::extract_with_summary(tree, source))
        .unwrap_or_default();
    if let Some(sink) = http_summaries {
        if !summary.is_empty() {
            sink.insert(path.to_path_buf(), summary);
        }
    }
    let route_handlers = super::http_evidence::route_pairs_from_facts(&routes);
    let http_call_facts = parsed_go
        .as_ref()
        .map(|tree| http_clients::extract_go_facts_from_tree(tree, source))
        .unwrap_or_default();
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    let imports = extract_go_imports(&text, &in_code);
    let (queue_enqueues, queue_workers) = asynq::extract(&text, &imports, &in_code);
    LangFileFacts {
        go_embeds: parsed_go
            .as_ref()
            .map(|tree| embed::patterns(tree, source))
            .unwrap_or_default(),
        go_types: parsed_go
            .as_ref()
            .and_then(|tree| super::go_interfaces::extract(tree, source))
            .map(Box::new),
        go_names: parsed_go
            .as_ref()
            .and_then(|tree| super::go_testing::file_symbols(path, tree, source))
            .map(Box::new),
        runtime_files: reads.files,
        runtime_dirs: reads.dirs,
        path: path.to_path_buf(),
        package,
        module,
        imports,
        declarations,
        declaration_lines,
        references: extract_named(&symbols, go_ref_re(), |_| true),
        route_handlers,
        routes,
        http_calls,
        http_call_facts,
        queue_enqueues,
        queue_workers,
        mods: Vec::new(),
        ..Default::default()
    }
}

fn exclude_nested_go_modules(
    files: Vec<PathBuf>,
    roots: &[PathBuf],
    all_files: &[PathBuf],
) -> Vec<PathBuf> {
    let manifests: std::collections::HashSet<_> = all_files
        .iter()
        .filter(|path| path.ends_with("go.mod"))
        .filter_map(|path| path.parent())
        .collect();
    files
        .into_iter()
        .filter(|path| in_module(path, roots, |dir| manifests.contains(dir)))
        .collect()
}

/// The nearest configured root or module boundary determines ownership.
pub(super) fn in_module(
    path: &Path,
    roots: &[PathBuf],
    has_manifest: impl Fn(&Path) -> bool,
) -> bool {
    for dir in path.ancestors().skip(1) {
        if roots.iter().any(|root| root == dir) {
            return true;
        }
        if has_manifest(dir) {
            return false;
        }
    }
    false
}

fn extract_go_imports(source: &str, in_code: &dyn Fn(usize) -> bool) -> Vec<String> {
    let mut imports = extract_import_values(source, go_single_import_re(), in_code);
    for block in code_captures(source, go_import_block_re(), in_code) {
        imports.extend(extract_import_values(
            block.get(1).map(|m| m.as_str()).unwrap_or(""),
            go_quoted_re(),
            |_| true,
        ));
    }
    imports.sort();
    imports.dedup();
    imports
}

fn extract_import_values(source: &str, re: &Regex, in_code: impl Fn(usize) -> bool) -> Vec<String> {
    code_captures(source, re, in_code)
        .filter_map(|cap| {
            cap.get(1)
                .or_else(|| cap.get(2))
                .map(|m| m.as_str().to_string())
        })
        .collect()
}

fn extract_named(source: &str, re: &Regex, in_code: impl Fn(usize) -> bool) -> Vec<String> {
    let mut values: Vec<String> = code_captures(source, re, in_code)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string()))
        .collect();
    values.sort();
    values.dedup();
    values
}

fn go_single_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*import\s+(?:(?:[_A-Za-z][\w.]*|\.)\s+)?(?:"([^"]+)"|`([^`\r\n]+)`)"#)
            .expect("import")
    })
}

fn go_import_block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)import\s*\((.*?)\)").expect("block"))
}

fn go_quoted_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""([^"]+)"|`([^`\r\n]+)`"#).expect("quoted"))
}

fn go_ref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*)\b").expect("ref"))
}
