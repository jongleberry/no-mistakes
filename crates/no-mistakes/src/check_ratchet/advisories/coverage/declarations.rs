use super::{csharp, python, rust, swift};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashSet;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeclarationSpan {
    pub(super) name: String,
    pub(super) start_line: usize,
    pub(super) end_line: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FileDeclarations {
    pub(super) spans: Vec<DeclarationSpan>,
    pub(super) opaque_spans: Vec<(usize, usize)>,
    pub(super) ambiguous_names: FxHashSet<String>,
}

impl FileDeclarations {
    fn from_spans(spans: Vec<DeclarationSpan>) -> Self {
        Self {
            spans,
            opaque_spans: Vec::new(),
            ambiguous_names: FxHashSet::default(),
        }
    }

    pub(super) fn in_opaque_span(&self, line: usize) -> bool {
        self.opaque_spans
            .iter()
            .any(|&(start, end)| start <= line && line <= end)
    }

    pub(super) fn is_ambiguous_name(&self, name: &str) -> bool {
        self.ambiguous_names.contains(name)
    }
}

pub(super) fn for_file<'a>(
    cache: &'a mut BTreeMap<String, Result<FileDeclarations, String>>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    file: &str,
) -> Result<&'a FileDeclarations, &'a str> {
    cache
        .entry(file.to_owned())
        .or_insert_with(|| collect_for_file(root, sources, facts, file))
        .as_ref()
        .map_err(String::as_str)
}

pub(super) fn select_enclosing(declarations: &[DeclarationSpan], line: usize) -> Option<&str> {
    declarations
        .iter()
        .filter(|decl| decl.start_line <= line && line <= decl.end_line)
        .min_by_key(|decl| {
            (
                decl.end_line.saturating_sub(decl.start_line),
                Reverse(decl.start_line),
                Reverse(decl.name.matches("::").count()),
                decl.name.as_str(),
            )
        })
        .map(|decl| decl.name.as_str())
}

fn collect_for_file(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    file: &str,
) -> Result<FileDeclarations, String> {
    let path = normalize_path(&crate::config::resolve(root, Path::new(file)));
    if is_declaration_only_ts(&path) {
        return Ok(FileDeclarations::default());
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => {
            collect_from_ts_facts(&path, facts).map(FileDeclarations::from_spans)
        }
        Some("rs") => {
            let source = read_source(root, &path, sources, "Rust")?;
            let report = sources
                .rust_complexity(&path, &source, file)
                .map_err(|_| "failed to parse Rust source for declaration scopes".to_owned())?;
            Ok(rust::from_report(&report))
        }
        Some("cs") => {
            let source = read_source(root, &path, sources, "C#")?;
            csharp::collect(&source).map(FileDeclarations::from_spans)
        }
        Some("swift") => {
            let source = read_source(root, &path, sources, "Swift")?;
            swift::collect(&source).map(FileDeclarations::from_spans)
        }
        Some("py") => {
            let source = read_source(root, &path, sources, "Python")?;
            python::collect(&source).map(FileDeclarations::from_spans)
        }
        _ => Ok(FileDeclarations::default()),
    }
}

fn is_declaration_only_ts(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts")
}

fn read_source(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    language: &str,
) -> Result<std::sync::Arc<str>, String> {
    let failure = || format!("failed to read {language} source for declaration scopes");
    let guarded = sources
        .guarded_regular_path(root, path)
        .ok_or_else(failure)?;
    sources.read_source_path(&guarded).map_err(|_| failure())
}

fn collect_from_ts_facts(
    path: &Path,
    facts: &CheckFactMap,
) -> Result<Vec<DeclarationSpan>, String> {
    let Some(file_facts) = facts.ts.get(path) else {
        return Err("missing prepared declaration facts for TS/JS source".to_owned());
    };
    if file_facts.parse_error.is_some() {
        return Err("failed to parse TS/JS source for declaration scopes".to_owned());
    }
    let Some(declarations) = file_facts.complexity.declarations.as_deref() else {
        return Err("missing prepared declaration scopes for TS/JS source".to_owned());
    };
    Ok(declarations
        .iter()
        .map(|decl| DeclarationSpan {
            name: decl.name.clone(),
            start_line: decl.start_line as usize,
            end_line: decl.end_line as usize,
        })
        .collect())
}

#[cfg(test)]
pub(super) use super::rust::{from_report as from_rust_report, stable_declaration_name};
