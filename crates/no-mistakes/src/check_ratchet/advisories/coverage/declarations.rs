use super::{csharp, python, swift};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_metrics::FunctionComplexity;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeclarationSpan {
    pub(super) name: String,
    pub(super) start_line: usize,
    pub(super) end_line: usize,
}

pub(super) fn enclosing_declaration<'a>(
    cache: &'a mut BTreeMap<String, Vec<DeclarationSpan>>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    file: &str,
    line: usize,
) -> Option<&'a str> {
    let declarations = cache
        .entry(file.to_owned())
        .or_insert_with(|| collect_for_file(root, sources, facts, file));
    select_enclosing(declarations, line)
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
) -> Vec<DeclarationSpan> {
    let path = normalize_path(&crate::config::resolve(root, Path::new(file)));
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => {
            collect_from_ts_facts(&path, facts)
        }
        Some("rs") => read_source(root, &path, sources)
            .and_then(|source| sources.rust_complexity(&path, &source, file).ok())
            .map(|report| from_complexity(&report.functions))
            .unwrap_or_default(),
        Some("cs") => read_source(root, &path, sources)
            .map(|source| csharp::collect(&source))
            .unwrap_or_default(),
        Some("swift") => read_source(root, &path, sources)
            .map(|source| swift::collect(&source))
            .unwrap_or_default(),
        Some("py") => read_source(root, &path, sources)
            .map(|source| python::collect(&source))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn read_source(root: &Path, path: &Path, sources: &SourceStore) -> Option<std::sync::Arc<str>> {
    let guarded = sources.guarded_regular_path(root, path)?;
    sources.read_source_path(&guarded).ok()
}

fn collect_from_ts_facts(path: &Path, facts: &CheckFactMap) -> Vec<DeclarationSpan> {
    let Some(file_facts) = facts.ts.get(path) else {
        return Vec::new();
    };
    if file_facts.parse_error.is_some() {
        return Vec::new();
    }
    file_facts
        .complexity
        .declarations
        .as_deref()
        .map(|declarations| {
            declarations
                .iter()
                .map(|decl| DeclarationSpan {
                    name: decl.name.clone(),
                    start_line: decl.start_line,
                    end_line: decl.end_line,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn from_complexity(functions: &[FunctionComplexity]) -> Vec<DeclarationSpan> {
    functions
        .iter()
        .filter_map(|func| {
            let name = stable_declaration_name(&func.name)?;
            Some(DeclarationSpan {
                name: name.to_owned(),
                start_line: func.start_line as usize,
                end_line: func.end_line as usize,
            })
        })
        .collect()
}

/// Filters out scope-local anonymous ordinals (`arrow#1`, `anon#1`, `class#1`,
/// `closure#1`) so inserting covered inline callbacks cannot renumber a miss's
/// enclosing declaration, and strips duplicate-name body-hash suffixes so
/// inserting covered lines inside a function preserves identity.
pub(super) fn stable_declaration_name(raw: &str) -> Option<&str> {
    let base = strip_duplicate_body_hash(raw);
    if base.is_empty() || base.split("::").any(is_anonymous_ordinal) {
        return None;
    }
    Some(base)
}

fn strip_duplicate_body_hash(name: &str) -> &str {
    let trimmed = name.trim_end_matches('#');
    let Some((prefix, suffix)) = trimmed.rsplit_once('#') else {
        return name;
    };
    if suffix.len() == 16
        && suffix
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        prefix
    } else {
        name
    }
}

fn is_anonymous_ordinal(segment: &str) -> bool {
    let Some((kind, digits)) = segment.split_once('#') else {
        return false;
    };
    matches!(kind, "arrow" | "anon" | "class" | "closure")
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
}
