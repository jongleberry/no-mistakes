use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_files_parallel, SourceLanguage};
use super::strip::strip_comments_keep_strings;
#[path = "elixir_http_ast.rs"]
mod ast;
#[path = "elixir_declarations.rs"]
mod declarations;
#[path = "elixir_http.rs"]
mod http;
#[path = "elixir_loads.rs"]
mod loads;
#[path = "elixir_references.rs"]
mod references;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_elixir_facts(
    root: &Path,
    all_files: &[PathBuf],
    apps: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, apps);
    let mut files = files_under(all_files, &roots, "ex");
    files.extend(files_under(all_files, &roots, "exs"));
    files.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name != "mix.exs")
    });
    let mut facts =
        collect_files_parallel(files, SourceLanguage::Elixir, sources, |path, source| {
            parse_elixir_file(path, &roots, apps, source)
        });
    loads::retain_visible(&mut facts);
    facts
}

fn parse_elixir_file(
    path: &Path,
    roots: &[PathBuf],
    apps: &[String],
    source: &str,
) -> LangFileFacts {
    let text = strip_comments_keep_strings(source);
    let symbols = super::strip::mask_strings(&text);
    let mut declaration_lines = declarations::module_lines(&symbols);
    let names: Vec<_> = declaration_lines.keys().cloned().collect();
    let type_name = primary_module(&names, path.file_stem().and_then(|stem| stem.to_str()));
    declarations::add_short_names(&mut declaration_lines, names);
    let tree = http::parse_elixir(source);
    let route_handlers = tree
        .as_ref()
        .filter(|_| !elixir_test_tree(path, roots))
        .map(|tree| http::routes_from_tree(source, tree))
        .unwrap_or_default();
    let imports = extract_elixir_imports(&symbols);
    let (references, resolved_imports) =
        loads::dependencies(path, roots, source, tree.as_ref(), &imports);
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    LangFileFacts {
        path: path.to_path_buf(),
        package: owning_package(path, roots, apps),
        module: type_name,
        imports,
        resolved_imports,
        declarations,
        declaration_lines,
        references,
        route_handlers,
        routes: Vec::new(),
        http_calls: super::http_clients::extract_elixir(&text),
        http_call_facts: Vec::new(),
        queue_enqueues: Vec::new(),
        queue_workers: Vec::new(),
        mods: Vec::new(),
        ..Default::default()
    }
}

pub(super) fn primary_module(declarations: &[String], file_stem: Option<&str>) -> Option<String> {
    let pascal = file_stem.map(elixir_pascal_case);
    pascal
        .as_deref()
        .and_then(|stem| {
            declarations
                .iter()
                .find(|name| name == &stem || name.rsplit('.').next() == Some(stem))
                .cloned()
        })
        .or_else(|| declarations.first().cloned())
}

fn elixir_test_tree(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| {
        path.strip_prefix(root).is_ok_and(|rel| {
            rel.components()
                .any(|seg| seg.as_os_str() == std::ffi::OsStr::new("test"))
        })
    })
}

fn elixir_pascal_case(stem: &str) -> String {
    stem.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut out = String::new();
            for (i, ch) in part.chars().enumerate() {
                if i == 0 {
                    out.extend(ch.to_uppercase());
                } else {
                    out.push(ch);
                }
            }
            out
        })
        .collect()
}

pub(super) fn extract_elixir_imports(source: &str) -> Vec<String> {
    let mut values = Vec::new();
    for cap in elixir_import_re().captures_iter(source) {
        let path = cap[1].strip_prefix("Elixir.").unwrap_or(&cap[1]);
        let rest = source[cap.get(1).expect("module path").end()..].trim_start_matches([' ', '\t']);
        if rest.starts_with('*') {
            continue;
        }
        if rest.starts_with(".*") {
            continue;
        }
        if rest.starts_with('{') || rest.starts_with(".{") {
            values.extend(expand_brace_members(path, rest.trim_start_matches('.')));
        } else {
            values.push(path.to_string());
        }
    }
    values.sort();
    values.dedup();
    values
}

pub(super) fn expand_brace_members(prefix: &str, rest: &str) -> Vec<String> {
    let Some(body) = rest.strip_prefix('{') else {
        return Vec::new();
    };
    let Some((body, after)) = body.split_once('}') else {
        return Vec::new();
    };
    let after_line = after
        .split_once('\n')
        .map(|(line, _)| line)
        .unwrap_or(after)
        .trim_start_matches([' ', '\t']);
    if !(after_line.is_empty() || after_line.starts_with('#') || after_line.starts_with(';')) {
        return Vec::new();
    }
    if body.contains('{') {
        return Vec::new();
    }
    if body.contains('*') {
        return Vec::new();
    }
    body.split(',')
        .map(str::trim)
        .filter(|ident| elixir_module_re().is_match(ident))
        .map(|ident| format!("{prefix}.{ident}"))
        .collect()
}

fn elixir_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:alias|import|use)\s+([A-Z][A-Za-z0-9_]*(?:\.[A-Z][A-Za-z0-9_]*)*)")
            .expect("import")
    })
}

fn elixir_module_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[A-Z][A-Za-z0-9_]*(?:\.[A-Z][A-Za-z0-9_]*)*$").expect("elixir module")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_import_tests.rs"]
mod import_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_tests.rs"]
mod tests;
