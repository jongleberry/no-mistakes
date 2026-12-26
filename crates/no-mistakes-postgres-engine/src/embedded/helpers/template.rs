//! Helpers that return one untagged template whose interpolations are their
//! own parameters or calls to other template helpers, e.g.
//! `` (parent: string) => `(${parent} IS NULL)` ``.
//!
//! The template is summarized once per file as structured data. A call whose
//! every argument is a string literal splices the literals in as SQL text.

mod nested;

use super::split::{compose, plain, split, Marker};
use crate::embedded::placeholders::INTERNAL_PLACEHOLDER;
use crate::embedded::unpublished_sql_text;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use nested::{assemble_expanded, summarize_hole, Hole};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters};
use std::ops::Range;

const MAX_TEMPLATE_SLOTS: usize = 64;

#[derive(Clone, PartialEq, Eq)]
pub struct TemplateHelper {
    /// The whole template, each `${param}` kept as an internal placeholder.
    sql: RecoveredSql,
    /// Parameter index behind each placeholder, in text order.
    slots: Vec<usize>,
    parameters: usize,
}

/// One string-literal argument. `at` is the literal's physical location;
/// `None` keeps the helper `${param}` line (a synthetic site with no caller).
pub(crate) struct Spliced<'a> {
    pub(crate) text: std::borrow::Cow<'a, str>,
    pub(crate) at: Option<Marker>,
}

impl TemplateHelper {
    /// Splices one string literal per parameter. `None` for any other call shape.
    pub(crate) fn apply(&self, literals: &[Spliced<'_>]) -> Option<RecoveredSql> {
        if literals.len() != self.parameters
            || !literals.iter().all(|literal| splice_safe(&literal.text))
        {
            return None;
        }
        // `summarize` made exactly one placeholder per slot, in the same order.
        let markers = placeholder_ranges(&self.sql.sql);
        let (pieces, origins) = split(&self.sql, &markers);
        let mut parts = Vec::with_capacity(pieces.len() * 2);
        let mut pieces = pieces.into_iter();
        parts.extend(pieces.next());
        for ((slot, marker), piece) in self.slots.iter().zip(origins).zip(pieces) {
            // The literal was written once. Every use of that parameter reads
            // from the caller, not from this `${param}`.
            let at = literals[*slot].at.clone().unwrap_or(marker);
            parts.push(plain(literals[*slot].text.to_string(), at));
            parts.push(piece);
        }
        compose(parts)
    }
}

/// A literal is spliced verbatim, so it must keep the physical line map exact
/// and must not forge an internal marker.
fn splice_safe(text: &str) -> bool {
    !text.contains(['\n', '\r', '\u{10FFFE}', '\u{10FFFF}'])
}

fn placeholder_ranges(sql: &str) -> Vec<Range<usize>> {
    sql.match_indices(INTERNAL_PLACEHOLDER)
        .map(|(start, marker)| {
            let digits_start = start + marker.len();
            let digits = sql[digits_start..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            start..digits_start + digits
        })
        .collect()
}

/// Summarizes one callable, or `None` when it is not a literal-identifier
/// template (directly or by interpolating other template helpers).
pub(crate) fn summarize(
    params: &FormalParameters<'_>,
    returned: &Expression<'_>,
    source: &str,
    resolve_helper: &mut impl FnMut(&str) -> Option<TemplateHelper>,
) -> Option<TemplateHelper> {
    let names = parameter_names(params)?;
    if names.is_empty() {
        return None;
    }
    let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(returned) else {
        return None;
    };
    if template.expressions.is_empty() {
        return None;
    }
    let holes = template
        .expressions
        .iter()
        .map(|expression| summarize_hole(expression, &names, source, false, resolve_helper))
        .collect::<Option<Vec<_>>>()?;
    let sql = unpublished_sql_text(returned)?;
    let base = RecoveredSql::literal(returned, source, sql);
    if holes.iter().all(|hole| matches!(hole, Hole::Param(_))) {
        let slots: Vec<usize> = holes
            .into_iter()
            .map(|hole| match hole {
                Hole::Param(slot) => slot,
                _ => unreachable!(),
            })
            .collect();
        if placeholder_ranges(&base.sql).len() != slots.len() {
            return None;
        }
        return Some(TemplateHelper {
            sql: base,
            slots,
            parameters: names.len(),
        });
    }
    assemble_expanded(&base, holes, names.len())
}

/// Plain identifiers only: no default, rest, optional or destructured parameter.
fn parameter_names<'a>(params: &'a FormalParameters<'_>) -> Option<Vec<&'a str>> {
    if params.rest.is_some() {
        return None;
    }
    let mut names = Vec::with_capacity(params.items.len());
    for param in &params.items {
        let BindingPattern::BindingIdentifier(ident) = &param.pattern else {
            return None;
        };
        if param.initializer.is_some() || param.optional || names.contains(&ident.name.as_str()) {
            return None;
        }
        names.push(ident.name.as_str());
    }
    Some(names)
}
