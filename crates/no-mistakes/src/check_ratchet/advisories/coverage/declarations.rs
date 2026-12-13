use super::{csharp, python, swift};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_metrics::DeclarationSpan as RustDeclarationSpan;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeclarationSpan {
    pub(super) name: String,
    pub(super) start_line: usize,
    pub(super) end_line: usize,
}

pub(super) fn for_file<'a>(
    cache: &'a mut BTreeMap<String, Result<Vec<DeclarationSpan>, String>>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    file: &str,
) -> Result<&'a [DeclarationSpan], &'a str> {
    cache
        .entry(file.to_owned())
        .or_insert_with(|| collect_for_file(root, sources, facts, file))
        .as_deref()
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
) -> Result<Vec<DeclarationSpan>, String> {
    let path = normalize_path(&crate::config::resolve(root, Path::new(file)));
    if is_declaration_only_ts(&path) {
        return Ok(Vec::new());
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => {
            collect_from_ts_facts(&path, facts)
        }
        Some("rs") => {
            let source = read_source(root, &path, sources, "Rust")?;
            let report = sources
                .rust_complexity(&path, &source, file)
                .map_err(|err| {
                    format!("failed to parse Rust source for declaration scopes: {err}")
                })?;
            Ok(from_rust_declarations(&report.declarations))
        }
        Some("cs") => {
            let source = read_source(root, &path, sources, "C#")?;
            csharp::collect(&source)
        }
        Some("swift") => {
            let source = read_source(root, &path, sources, "Swift")?;
            swift::collect(&source)
        }
        Some("py") => {
            let source = read_source(root, &path, sources, "Python")?;
            python::collect(&source)
        }
        _ => Ok(Vec::new()),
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
    sources
        .guarded_regular_path(root, path)
        .and_then(|guarded| sources.read_source_path(&guarded).ok())
        .ok_or_else(|| format!("failed to read {language} source for declaration scopes"))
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
            start_line: decl.start_line,
            end_line: decl.end_line,
        })
        .collect())
}

fn from_rust_declarations(declarations: &[RustDeclarationSpan]) -> Vec<DeclarationSpan> {
    declarations
        .iter()
        .filter_map(|decl| {
            let name = stable_declaration_name(&decl.name)?;
            Some(DeclarationSpan {
                name: name.to_owned(),
                start_line: decl.start_line as usize,
                end_line: decl.end_line as usize,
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
