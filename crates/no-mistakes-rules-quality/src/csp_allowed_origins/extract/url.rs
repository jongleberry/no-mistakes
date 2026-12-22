mod prefix;

use super::super::finite::{DeferredUrl, FiniteExpr};
use super::super::{
    CollectedOrigins, CspDirective, OriginRef, ParsedOrigin, UnanalyzableReason, UnanalyzableRef,
};
use super::scopes::{FiniteEval, LexicalScopes};
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

pub(super) use prefix::is_global_or_bare;
pub(in crate::csp_allowed_origins) use prefix::{
    is_guaranteed_non_third_party_prefix, static_origin_prefix,
};

pub(super) fn record_url_expr(
    collected: &mut CollectedOrigins,
    source: &str,
    expr: &Expression<'_>,
    directive: CspDirective,
    scopes: &LexicalScopes,
) {
    let span = expr.span().start;
    match scopes.eval_finite_status(expr) {
        FiniteEval::Finite(FiniteExpr::Values(values)) => {
            record_static_urls(collected, source, span, directive, &values);
            return;
        }
        FiniteEval::Finite(deferred) => {
            collected.deferred_urls.push(DeferredUrl {
                line: line_number(source, span),
                directive,
                expr: deferred,
                prefix_only: false,
            });
            return;
        }
        FiniteEval::Overflow => {
            record_unanalyzable(
                collected,
                source,
                span,
                UnanalyzableReason::DynamicUrl(directive),
            );
            return;
        }
        FiniteEval::Unknown => {}
    }
    if let Expression::ConditionalExpression(cond) = unwrap_ts_wrappers(expr) {
        record_url_expr(collected, source, &cond.consequent, directive, scopes);
        record_url_expr(collected, source, &cond.alternate, directive, scopes);
        return;
    }
    if let Some(prefix) = prefix::finite_url_prefix(expr, scopes) {
        match prefix {
            FiniteExpr::Values(prefixes) => {
                record_prefixes_or_dynamic(collected, source, span, directive, &prefixes);
            }
            deferred => collected.deferred_urls.push(DeferredUrl {
                line: line_number(source, span),
                directive,
                expr: deferred,
                prefix_only: true,
            }),
        }
        return;
    }
    record_unanalyzable(
        collected,
        source,
        span,
        UnanalyzableReason::DynamicUrl(directive),
    );
}

pub(super) fn record_static_url(
    collected: &mut CollectedOrigins,
    source: &str,
    span_start: u32,
    directive: CspDirective,
    url: &str,
) {
    if let Some(origin) = ParsedOrigin::parse(url) {
        collected.refs.push(OriginRef {
            line: line_number(source, span_start),
            directive,
            origin,
        });
    } else if ParsedOrigin::is_network_like_url(url) {
        record_unanalyzable(
            collected,
            source,
            span_start,
            UnanalyzableReason::UnparsedUrl(directive),
        );
    }
}

fn record_static_urls(
    collected: &mut CollectedOrigins,
    source: &str,
    span_start: u32,
    directive: CspDirective,
    urls: &[String],
) {
    let line = line_number(source, span_start);
    let mut seen = Vec::new();
    for url in urls {
        if let Some(origin) = ParsedOrigin::parse(url) {
            if !seen.contains(&origin) {
                seen.push(origin.clone());
                collected.refs.push(OriginRef {
                    line,
                    directive,
                    origin,
                });
            }
        } else if ParsedOrigin::is_network_like_url(url) {
            record_unanalyzable(
                collected,
                source,
                span_start,
                UnanalyzableReason::UnparsedUrl(directive),
            );
        }
    }
}

pub(super) fn record_unanalyzable(
    collected: &mut CollectedOrigins,
    source: &str,
    span: u32,
    reason: UnanalyzableReason,
) {
    collected.unanalyzable.push(UnanalyzableRef {
        line: line_number(source, span),
        reason,
    });
}

fn record_prefixes_or_dynamic(
    collected: &mut CollectedOrigins,
    source: &str,
    span: u32,
    dir: CspDirective,
    prefixes: &[String],
) {
    let mut urls = Vec::new();
    for prefix in prefixes {
        if let Some(origin_url) = static_origin_prefix(prefix) {
            urls.push(origin_url);
        } else if !is_guaranteed_non_third_party_prefix(prefix) {
            record_unanalyzable(collected, source, span, UnanalyzableReason::DynamicUrl(dir));
            return;
        }
    }
    record_static_urls(collected, source, span, dir, &urls);
}
