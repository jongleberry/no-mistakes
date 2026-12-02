mod leading;
mod relation;

use self::relation::strip_relation_identifier;
use super::fragment::{literal_origins, preceding_tokens, push_clean};
use crate::embedded::helpers::sentinel;
use crate::embedded::walk::{resolve::compose, ScopeVisitor};
use crate::embedded::{placeholders, tags, CallSqlFragment, CallSqlFragmentAssembly};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{BinaryOperator, Expression, TemplateLiteral};
use oxc_span::GetSpan;

pub(super) fn collect_addition<'a>(
    visitor: &ScopeVisitor<'_>,
    expr: &'a Expression<'a>,
    context_sql: Option<&str>,
    append_site: Option<u32>,
    depth: u8,
    out: &mut Vec<CallSqlFragment>,
) {
    let mut leaves = Vec::new();
    flatten_add(expr, &mut leaves);
    let span = expr.span();
    let line = byte_offset_to_line(visitor.source, span.start as usize);
    let mut combined = vec![String::new()];
    let mut leading_static = String::new();
    let mut leading_pieces = append_site.map(|_| Vec::new());
    let mut leading_fragment = None;
    let mut seen_opaque = false;
    let mut placeholders_used = 0usize;
    let mut trailing = Vec::new();
    let cap = crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;
    for leaf in leaves {
        let pieces = super::relations::leaf_pieces(visitor, leaf, &combined, context_sql, depth);
        if let Some(pieces) = pieces {
            let preceding = seen_opaque.then(|| preceding_tokens(context_sql, &combined));
            if pieces.len() == 1 {
                let piece = &pieces[0];
                combined.iter_mut().for_each(|c| c.push_str(piece));
                if !seen_opaque {
                    leading_static.push_str(piece);
                    if let Some(pieces) = &mut leading_pieces {
                        pieces.push((leaf, piece.len()));
                    }
                } else {
                    trailing.push((piece.clone(), leaf, preceding));
                }
                continue;
            }
            if combined.len().saturating_mul(pieces.len()) <= cap {
                let mut next = Vec::with_capacity(combined.len() * pieces.len());
                for base in &combined {
                    for piece in &pieces {
                        next.push(format!("{base}{piece}"));
                    }
                }
                combined = next;
                if seen_opaque {
                    for piece in pieces {
                        trailing.push((piece, leaf, preceding));
                    }
                } else {
                    leading_pieces = None;
                }
                continue;
            }
        }
        if !seen_opaque {
            leading_fragment = leading_pieces
                .as_deref()
                .and_then(|pieces| leading::recover(visitor, &leading_static, pieces, append_site));
            strip_relation_identifier(&mut leading_static);
        }
        seen_opaque = true;
        placeholders_used += 1;
        let ph = placeholders::internal_placeholder(placeholders_used);
        for candidate in &mut combined {
            strip_relation_identifier(candidate);
            candidate.push_str(&ph);
        }
    }
    combined.dedup();
    let first_combined = out.len();
    for sql in combined {
        if !sql.trim().is_empty() {
            push_clean(
                out,
                sql,
                line,
                (span.start, span.end),
                context_sql,
                append_site,
            );
        }
    }
    if seen_opaque && (leading_fragment.is_some() || !trailing.is_empty()) {
        for fragment in &mut out[first_combined..] {
            fragment.assembly =
                CallSqlFragmentAssembly::OpaqueConcatenation(leading_fragment.take());
        }
        let effective_ctx = context_sql
            .or_else(|| (!leading_static.trim().is_empty()).then_some(leading_static.as_str()));
        for (piece, leaf, preceding) in trailing {
            let span = leaf.span();
            let first = out.len();
            push_clean(
                out,
                piece,
                byte_offset_to_line(visitor.source, span.start as usize),
                (span.start, span.end),
                effective_ctx,
                append_site,
            );
            for fragment in &mut out[first..] {
                fragment.assembly = CallSqlFragmentAssembly::TrailingPiece;
                fragment.preceding_tokens = preceding;
                fragment.source_origins = literal_origins(visitor, leaf, &fragment.sql);
            }
        }
    }
}

fn flatten_add<'a>(expr: &'a Expression<'a>, out: &mut Vec<&'a Expression<'a>>) {
    let expr = unwrap_ts_wrappers(expr);
    if let Expression::BinaryExpression(binary) = expr {
        if binary.operator == BinaryOperator::Addition {
            flatten_add(&binary.left, out);
            flatten_add(&binary.right, out);
            return;
        }
    }
    out.push(expr);
}

pub(super) fn partial_parameterized_template(template: &TemplateLiteral<'_>) -> String {
    let mut out = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        out.push_str(&tags::quasi_text(quasi, false));
        if template.expressions.get(index).is_some() {
            out.push_str(&placeholders::internal_bind(index + 1));
        }
    }
    out
}

pub(super) fn partial_template(
    visitor: &ScopeVisitor<'_>,
    template: &TemplateLiteral<'_>,
    depth: u8,
) -> String {
    let mut out = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        out.push_str(&tags::quasi_text(quasi, false));
        if let Some(expr) = template.expressions.get(index) {
            if let Some(piece) = partial_atom(visitor, expr, depth) {
                out.push_str(&piece);
            } else {
                out.push_str(&placeholders::internal_placeholder(index + 1));
            }
        }
    }
    out
}

pub(super) fn partial_atom(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    depth: u8,
) -> Option<String> {
    if depth == 0 {
        return None;
    }
    let expr = unwrap_ts_wrappers(expr);
    let text = match expr {
        Expression::StringLiteral(literal) => {
            Some(no_mistakes_ts_facts::ast::js_literal(literal).into_owned())
        }
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            crate::embedded::unpublished_sql_text(expr)
        }
        Expression::TemplateLiteral(template) => {
            Some(partial_template(visitor, template, depth - 1))
        }
        Expression::Identifier(ident) => {
            let binding = visitor.lookup(ident.name.as_str())?;
            if binding.kind == crate::embedded::EmbeddedSqlKind::Dynamic {
                None
            } else {
                binding.sql
            }
        }
        _ => compose::static_fragment(expr, visitor),
    }?;
    (!text.contains('\0') && !sentinel::contains(&text)).then_some(text)
}
