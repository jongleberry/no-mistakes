use super::declaration_lines::named_declarations;
use super::facts::{collect_files_parallel, configured_roots, files_under, owning_package};
use super::facts::{KotlinSymbols, LangFactMap, LangFileFacts, SubjectSymbols};
use super::strip::{mask_strings, strip_comments_keep_strings};
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(super) struct Syntax {
    pub(super) extension: &'static str,
    pub(super) package_pattern: &'static Regex,
    pub(super) declaration_pattern: &'static Regex,
    pub(super) imports: fn(&str) -> Vec<String>,
    pub(super) routes: fn(&str) -> Vec<(String, String)>,
    pub(super) symbols: fn(&str) -> Option<Box<KotlinSymbols>>,
    pub(super) subject: fn(&str) -> Option<Box<SubjectSymbols>>,
}

pub(super) fn collect(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
    syntax: Syntax,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let files = files_under(all_files, &roots, syntax.extension);
    collect_files_parallel(files, |path| {
        let source = sources.read_path(path).ok()?;
        let package = owning_package(path, &roots, packages);
        Some(file_facts(path, package, &source, &syntax))
    })
}

fn file_facts(
    path: &Path,
    package: Option<String>,
    source: &str,
    syntax: &Syntax,
) -> LangFileFacts {
    let text = strip_comments_keep_strings(source);
    let symbols = mask_strings(&text);
    let namespace = extract_package(&text, syntax.package_pattern);
    let (declarations, declaration_lines): (Vec<_>, _) =
        named_declarations(&symbols, syntax.declaration_pattern)
            .into_iter()
            .unzip();
    let type_name = primary_type(
        &declarations,
        path.file_stem().and_then(|stem| stem.to_str()),
    );
    let module = match (namespace, type_name) {
        (Some(namespace), Some(name)) => Some(format!("{namespace}.{name}")),
        (None, name) | (_, name @ None) => name,
    };
    LangFileFacts {
        path: path.to_path_buf(),
        package,
        module,
        imports: (syntax.imports)(&symbols),
        declarations,
        declaration_lines,
        references: references(&symbols),
        route_handlers: (syntax.routes)(&text),
        http_calls: super::http_clients::extract_jvm(&text),
        kotlin: (syntax.symbols)(source),
        subject: (syntax.subject)(source),
        ..LangFileFacts::default()
    }
}

pub(super) fn extract_package(source: &str, pattern: &Regex) -> Option<String> {
    let capture = pattern.captures(source)?;
    Some(capture.get(1)?.as_str().to_string())
}

pub(super) fn primary_type(declarations: &[String], file_stem: Option<&str>) -> Option<String> {
    if let Some(stem) = file_stem.filter(|stem| declarations.iter().any(|name| name == *stem)) {
        Some(stem.to_string())
    } else {
        declarations.first().cloned()
    }
}

fn references(source: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let pattern = RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*)\b").expect("ref"));
    let mut names: Vec<_> = pattern
        .captures_iter(source)
        .filter_map(|capture| capture.get(1).map(|name| name.as_str().to_string()))
        .collect();
    names.sort();
    names.dedup();
    names
}
