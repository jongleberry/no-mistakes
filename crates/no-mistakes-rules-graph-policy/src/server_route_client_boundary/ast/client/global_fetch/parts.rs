use oxc_ast::ast::{Argument, BinaryOperator, Expression, IdentifierReference, NewExpression};
use oxc_semantic::Scoping;
use oxc_syntax::reference::ReferenceId;

pub(super) enum UrlPart {
    Static(String),
    Ref(ReferenceId),
    Dynamic,
}

pub(super) enum UrlArg {
    Parts(Vec<UrlPart>),
    UrlCtor {
        via_global_this: bool,
        input: Box<UrlArg>,
        base: Option<Box<UrlArg>>,
    },
    RequestCtor {
        via_global_this: bool,
        input: Box<UrlArg>,
    },
}

enum CtorKind {
    Url { via_global_this: bool },
    Request { via_global_this: bool },
}

pub(super) fn collect_url_arg(expr: &Expression<'_>, scoping: &Scoping) -> Option<UrlArg> {
    let expr = expr.get_inner_expression();
    if let Expression::NewExpression(new_expr) = expr {
        return collect_new_ctor(new_expr, scoping);
    }
    let mut parts = Vec::new();
    collect_expr_parts(expr, &mut parts);
    if matches!(parts.first(), Some(UrlPart::Dynamic)) {
        None
    } else {
        Some(UrlArg::Parts(parts))
    }
}

fn collect_new_ctor(new_expr: &NewExpression<'_>, scoping: &Scoping) -> Option<UrlArg> {
    let kind = global_ctor_kind(&new_expr.callee, scoping)?;
    let input = Box::new(collect_url_arg(
        new_expr
            .arguments
            .first()
            .and_then(Argument::as_expression)?,
        scoping,
    )?);
    match kind {
        CtorKind::Url { via_global_this } => {
            let base = new_expr
                .arguments
                .get(1)
                .and_then(Argument::as_expression)
                .and_then(|expr| collect_url_arg(expr, scoping))
                .map(Box::new);
            Some(UrlArg::UrlCtor {
                via_global_this,
                input,
                base,
            })
        }
        CtorKind::Request { via_global_this } => Some(UrlArg::RequestCtor {
            via_global_this,
            input,
        }),
    }
}

fn global_ctor_kind(callee: &Expression<'_>, scoping: &Scoping) -> Option<CtorKind> {
    match callee.get_inner_expression() {
        Expression::Identifier(id) if is_unresolved(id, scoping) => match id.name.as_str() {
            "URL" => Some(CtorKind::Url {
                via_global_this: false,
            }),
            "Request" => Some(CtorKind::Request {
                via_global_this: false,
            }),
            _ => None,
        },
        expr => {
            let member = expr.as_member_expression()?;
            if !is_unresolved_global(member.object(), "globalThis", scoping) {
                return None;
            }
            match no_mistakes_core::ast::member_property_name(member).as_deref() {
                Some("URL") => Some(CtorKind::Url {
                    via_global_this: true,
                }),
                Some("Request") => Some(CtorKind::Request {
                    via_global_this: true,
                }),
                _ => None,
            }
        }
    }
}

pub(super) fn collect_expr_parts(expr: &Expression<'_>, out: &mut Vec<UrlPart>) {
    if matches!(out.last(), Some(UrlPart::Dynamic)) {
        return;
    }
    match expr.get_inner_expression() {
        Expression::StringLiteral(lit) => {
            push_static(no_mistakes_core::ast::js_literal(lit).into_owned(), out);
        }
        Expression::TemplateLiteral(template) => {
            for (index, quasi) in template.quasis.iter().enumerate() {
                push_static(
                    no_mistakes_core::ast::template_quasi_text(quasi).into_owned(),
                    out,
                );
                if let Some(sub) = template.expressions.get(index) {
                    collect_expr_parts(sub, out);
                    if matches!(out.last(), Some(UrlPart::Dynamic)) {
                        return;
                    }
                }
            }
        }
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            collect_expr_parts(&bin.left, out);
            collect_expr_parts(&bin.right, out);
        }
        Expression::Identifier(id) => {
            out.push(id.reference_id.get().map_or(UrlPart::Dynamic, UrlPart::Ref));
        }
        _ => out.push(UrlPart::Dynamic),
    }
}

fn push_static(text: String, out: &mut Vec<UrlPart>) {
    if !text.is_empty() {
        out.push(UrlPart::Static(text));
    }
}

pub(super) fn has_http_scheme_prefix(text: &str) -> bool {
    text.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        || text
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
}

pub(super) fn is_guaranteed_relative_url(prefix: &str, is_complete: bool) -> bool {
    let mut chars = prefix
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'));
    let Some(first) = chars.next() else {
        return is_complete;
    };
    if !first.is_ascii_alphabetic() {
        return true;
    }
    for ch in chars {
        if ch == ':' {
            return false;
        }
        if !(ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.')) {
            return true;
        }
    }
    is_complete
}

pub(super) fn is_unresolved(id: &IdentifierReference<'_>, scoping: &Scoping) -> bool {
    id.reference_id
        .get()
        .is_some_and(|rid| scoping.get_reference(rid).symbol_id().is_none())
}

pub(super) fn is_unresolved_global(expr: &Expression<'_>, name: &str, scoping: &Scoping) -> bool {
    matches!(expr.get_inner_expression(), Expression::Identifier(id) if id.name == name && is_unresolved(id, scoping))
}
