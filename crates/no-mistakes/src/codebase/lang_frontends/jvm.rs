use super::declaration_lines::named_declarations;
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_files_parallel, SourceLanguage};
use super::strip::{mask_strings, strip_comments_keep_strings};
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct JvmFile {
    pub(super) namespace: Option<String>,
    pub(super) symbols: OnceLock<Option<JvmSymbols>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum JvmSymbols {
    Java(std::sync::Arc<super::facts::SubjectSymbols>),
    Kotlin(std::sync::Arc<super::facts::KotlinSymbols>),
}

pub(crate) fn extract_jvm_symbols(
    root: tree_sitter::Node<'_>,
    source: &str,
    kotlin: bool,
) -> JvmSymbols {
    if kotlin {
        JvmSymbols::Kotlin(std::sync::Arc::new(
            super::kotlin::collect_correspondence_symbols_from_root(root, source),
        ))
    } else {
        JvmSymbols::Java(std::sync::Arc::new(
            super::correspondence_symbols::java_symbols(root, source),
        ))
    }
}

// The graph compares Java module prefixes. Kotlin instead uses the parsed
// package header, including for files without a primary type. Only rule out
// simple complete headers here. Leave escaped or unusual syntax to the parser.
fn kotlin_namespace_hint(text: &str, syntax: &Syntax) -> Option<String> {
    if syntax.extension != "kt" {
        return None;
    }
    let captures = syntax.package_pattern.captures(text.trim_start())?;
    let header = captures.get(0)?;
    let name = captures.get(1)?;
    let rest = text.trim_start()[name.end()..].trim_start_matches([' ', '\t']);
    (header.start() == 0
        && !name.as_str().ends_with('.')
        && (rest.is_empty() || rest.starts_with([';', '\r', '\n'])))
    .then(|| name.as_str().to_owned())
}

pub(super) struct Syntax {
    pub(super) language: SourceLanguage,
    pub(super) extension: &'static str,
    pub(super) package_pattern: &'static Regex,
    pub(super) declaration_pattern: &'static Regex,
    pub(super) imports: fn(&str) -> Vec<String>,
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
    collect_files_parallel(files, syntax.language, sources, |path, source| {
        let package = owning_package(path, &roots, packages);
        let mut file = file_facts(path, package, source, &syntax);
        if source.contains("Mapping") {
            if let Some(tree) = sources.queue_tree(path, source) {
                super::http_routes::spring(tree.root_node(), source, &mut file);
            }
        }
        file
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
    let http_call_facts = super::http_clients::extract_jvm(&text);
    LangFileFacts {
        path: path.to_path_buf(),
        package,
        jvm: Some(Box::new(JvmFile {
            namespace: kotlin_namespace_hint(&text, syntax),
            ..Default::default()
        })),
        module,
        imports: (syntax.imports)(&symbols),
        declarations,
        declaration_lines,
        references: references(&symbols),
        http_calls: super::http_evidence::call_paths_from_facts(&http_call_facts),
        http_call_facts,
        ..LangFileFacts::default()
    }
}

pub(super) fn extract_package(source: &str, pattern: &Regex) -> Option<String> {
    let capture = pattern.captures(source)?;
    Some(capture.get(1)?.as_str().to_string())
}

pub(super) fn parse_jvm_symbols(path: &Path, sources: &SourceStore) -> Option<JvmSymbols> {
    if let Some(symbols) = sources.take_jvm_discovery_symbols(path) {
        return Some(symbols);
    }
    let source = no_mistakes_rule_kernel::source_access::reread_source(sources, path)?;
    let ext = path.extension()?.to_str()?;
    let cached = sources.existing_queue_tree(path);
    if let Some(tree) = cached {
        return Some(extract_jvm_symbols(
            tree.root_node(),
            &source,
            ext != "java",
        ));
    }
    #[cfg(any(test, feature = "test-support"))]
    crate::ast::record_parse_path(path);
    if ext == "java" {
        return Some(JvmSymbols::Java(std::sync::Arc::new(
            super::correspondence_symbols::java(&source)?,
        )));
    }
    Some(JvmSymbols::Kotlin(std::sync::Arc::new(
        super::kotlin::collect_correspondence_symbols(&source)?,
    )))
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
