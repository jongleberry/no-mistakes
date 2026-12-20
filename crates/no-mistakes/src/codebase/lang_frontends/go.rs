use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::http_clients::{self, code_captures};
use super::strip::strip_comments_keep_strings_go;
#[path = "go_declarations.rs"]
mod declarations;
#[path = "go_http.rs"]
mod http;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_go_facts(
    root: &Path,
    all_files: &[PathBuf],
    modules: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, modules);
    let files = exclude_nested_go_modules(files_under(all_files, &roots, "go"), &roots, all_files);
    let manifests: HashMap<PathBuf, Option<String>> = roots
        .iter()
        .map(|module_root| (module_root.clone(), read_go_module(module_root, sources)))
        .collect();
    super::facts::collect_files_parallel(files, |path| {
        parse_go_file(path, &roots, modules, &manifests, sources)
    })
}

fn parse_go_file(
    path: &Path,
    roots: &[PathBuf],
    modules: &[String],
    manifests: &HashMap<PathBuf, Option<String>>,
    sources: &SourceStore,
) -> Option<LangFileFacts> {
    let source = sources.read_path(path).ok()?;
    let text = strip_comments_keep_strings_go(&source);
    let in_code = http_clients::go_in_code(&text);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, modules);
    let module = go_import_path(path, roots, manifests);
    let declaration_lines = declarations::extract_go_declarations(&symbols);
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let parsed_go = http::parse_go(&source);
    let routes = parsed_go
        .as_ref()
        .map(|tree| http::extract_from_tree(tree, &source))
        .unwrap_or_default();
    let route_handlers = super::http_evidence::route_pairs_from_facts(&routes);
    let http_call_facts = parsed_go
        .as_ref()
        .map(|tree| http_clients::extract_go_facts_from_tree(tree, &source))
        .unwrap_or_default();
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    Some(LangFileFacts {
        go_types: parsed_go
            .as_ref()
            .and_then(|tree| super::go_interfaces::extract(tree, &source))
            .map(Box::new),
        path: path.to_path_buf(),
        package,
        module,
        imports: extract_go_imports(&text, &in_code),
        declarations,
        declaration_lines,
        references: extract_named(&symbols, go_ref_re(), |_| true),
        route_handlers,
        routes,
        http_calls,
        http_call_facts,
        queue_enqueues: extract_named(&text, asynq_task_re(), &in_code),
        queue_workers: extract_named(&text, asynq_handle_re(), &in_code),
        mods: Vec::new(),
        ..Default::default()
    })
}

fn exclude_nested_go_modules(
    files: Vec<PathBuf>,
    roots: &[PathBuf],
    all_files: &[PathBuf],
) -> Vec<PathBuf> {
    let go_mod_dirs: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("go.mod"))
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    files
        .into_iter()
        .filter(|path| {
            let Some(owner) = roots
                .iter()
                .filter(|root| path.starts_with(root))
                .max_by_key(|root| root.components().count())
            else {
                return false;
            };
            !go_mod_dirs.iter().any(|dir| {
                path.starts_with(dir)
                    && dir.starts_with(owner)
                    && dir != owner
                    && !roots.iter().any(|root| root == dir)
            })
        })
        .collect()
}

fn read_go_module(root: &Path, sources: &SourceStore) -> Option<String> {
    sources
        .read_path(&crate::config::resolve(root, Path::new("go.mod")))
        .ok()
        .and_then(|source| {
            source.lines().find_map(|line| {
                line.strip_prefix("module ")
                    .map(|value| value.split("//").next().unwrap_or(value).trim().to_string())
            })
        })
}

fn go_import_path(
    path: &Path,
    roots: &[PathBuf],
    manifests: &HashMap<PathBuf, Option<String>>,
) -> Option<String> {
    let root = roots
        .iter()
        .filter(|candidate| path.starts_with(candidate))
        .max_by_key(|candidate| candidate.components().count())?;
    let module = manifests.get(root).cloned().flatten();
    let rel = path.parent()?.strip_prefix(root).ok()?;
    let suffix = no_mistakes_invocation::RepoPath::slash_os_display(rel);
    match (module, suffix.as_str()) {
        (Some(module), "") => Some(module),
        (Some(module), suffix) => Some(format!("{module}/{suffix}")),
        (None, "") => root
            .file_name()
            .map(|name| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(name))),
        (None, suffix) => Some(suffix.to_string()),
    }
}

fn extract_go_imports(source: &str, in_code: &dyn Fn(usize) -> bool) -> Vec<String> {
    let mut imports = extract_named(source, go_single_import_re(), in_code);
    for block in code_captures(source, go_import_block_re(), in_code) {
        imports.extend(extract_named(
            block.get(1).map(|m| m.as_str()).unwrap_or(""),
            go_quoted_re(),
            |_| true,
        ));
    }
    imports.sort();
    imports.dedup();
    imports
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
        Regex::new(r#"(?m)^\s*import\s+(?:(?:[_A-Za-z][\w.]*|\.)\s+)?"([^"]+)""#).expect("import")
    })
}

fn go_import_block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)import\s*\((.*?)\)").expect("block"))
}

fn go_quoted_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""([^"]+)""#).expect("quoted"))
}

fn go_ref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*)\b").expect("ref"))
}

fn asynq_task_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"asynq\.NewTask\(\s*"([^"]+)""#).expect("task"))
}

fn asynq_handle_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"HandleFunc\(\s*"([^"/][^"]*)""#).expect("handle"))
}
