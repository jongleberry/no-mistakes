use super::declarations::{DeclarationSpan, FileDeclarations};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_metrics::{DeclarationSpan as RustDeclarationSpan, RustComplexityReport};

pub(super) fn from_report(report: &RustComplexityReport) -> FileDeclarations {
    let spans = from_declarations(&report.declarations);
    let ambiguous_names = ambiguous_declaration_names(&spans);
    FileDeclarations {
        spans,
        opaque_spans: report
            .opaque_macro_spans
            .iter()
            .map(|&(start, end)| (start as usize, end as usize))
            .collect(),
        ambiguous_names,
    }
}

// Any normalized Rust declaration name that appears more than once in a file
// (sibling closures after ordinal stripping, `#[cfg]`-gated duplicates, or
// sibling block-scoped locals) cannot be distinguished safely by scope name.
fn ambiguous_declaration_names(declarations: &[DeclarationSpan]) -> FxHashSet<String> {
    let mut counts: FxHashMap<&str, usize> = fx_map();
    for declaration in declarations {
        *counts.entry(declaration.name.as_str()).or_default() += 1;
    }
    let mut names = fx_set();
    for declaration in declarations {
        if counts[declaration.name.as_str()] > 1 {
            names.insert(declaration.name.clone());
        }
    }
    names
}

fn from_declarations(declarations: &[RustDeclarationSpan]) -> Vec<DeclarationSpan> {
    declarations
        .iter()
        .filter_map(|decl| {
            Some(DeclarationSpan {
                name: stable_declaration_name(&decl.name)?,
                start_line: decl.start_line as usize,
                end_line: decl.end_line as usize,
            })
        })
        .collect()
}

/// Drops anonymous declarations, replaces enclosing anonymous ordinals with
/// ordinal-free placeholders, and strips duplicate-name body hashes.
pub(super) fn stable_declaration_name(raw: &str) -> Option<String> {
    let base = strip_duplicate_body_hash(raw);
    if base.is_empty() {
        return None;
    }
    let segments: Vec<&str> = base.split("::").collect();
    if segments
        .last()
        .is_some_and(|segment| anonymous_ordinal_kind(segment).is_some())
    {
        return None;
    }
    let normalized = segments
        .into_iter()
        .map(|segment| match anonymous_ordinal_kind(segment) {
            Some(kind) => format!("<{kind}>"),
            None => segment.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("::");
    Some(normalized)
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

fn anonymous_ordinal_kind(segment: &str) -> Option<&'static str> {
    let (kind, digits) = segment.split_once('#')?;
    let kind = match kind {
        "arrow" => "arrow",
        "anon" => "anon",
        "class" => "class",
        "closure" => "closure",
        _ => return None,
    };
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(kind)
}
