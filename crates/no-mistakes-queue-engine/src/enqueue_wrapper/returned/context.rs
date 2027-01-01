//! The sender body identifies which argument supplies a deduplication key.
//! Only the invocation can tell whether that argument is the active job.
use super::{body, referenced_symbol, QueueVisitor};
use crate::enqueue_wrapper::closed_property;
use crate::facts::wrapper::{Token, WrapperSite};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression};

#[derive(Clone, Debug)]
pub(crate) struct Context {
    pub(crate) worker_index: Option<usize>,
    case: Option<crate::dedup_case::DedupCase>,
    arguments: Vec<(bool, bool)>,
}

impl Context {
    pub(super) fn read(v: &QueueVisitor<'_>, call: &CallExpression<'_>) -> Option<Box<Self>> {
        if !v.workers.inside() || v.workers.shared_processor() {
            return None;
        }
        let arguments = call
            .arguments
            .iter()
            .map_while(Argument::as_expression)
            .map(|expr| {
                let expr = expr.get_inner_expression();
                (v.tracks_job_token(expr), v.tracks_job_object(expr))
            })
            .collect();
        Some(Box::new(Self {
            worker_index: None,
            case: v.current_case.clone(),
            arguments,
        }))
    }
}

pub(super) fn apply(wrapper: &mut WrapperSite, context: Option<&Context>) {
    let Some(context) = context else { return };
    wrapper.current_case.clone_from(&context.case);
    for token in &mut wrapper.tokens {
        let matches = match *token {
            Token::Argument(i) => context.arguments.get(i).map(|a| a.0),
            Token::Job(i) => context.arguments.get(i).map(|a| a.1),
            Token::Unknown => continue,
        };
        if let Some(reused) = matches {
            wrapper.dedup |= reused;
        } else {
            *token = Token::Unknown;
        }
    }
}

pub(super) fn tokens<'a>(
    v: &QueueVisitor<'a>,
    inner: &'a Expression<'a>,
    call: &'a CallExpression<'a>,
) -> Vec<Token> {
    let Some(options) = call.arguments.get(2) else {
        return Vec::new();
    };
    let Some(Expression::ObjectExpression(object)) = options
        .as_expression()
        .map(Expression::get_inner_expression)
    else {
        return vec![Token::Unknown];
    };
    let dedup = match closed_property(object, "deduplication") {
        Some(Some(Expression::ObjectExpression(dedup))) => closed_property(dedup, "id"),
        value => value,
    };
    [closed_property(object, "jobId"), dedup]
        .into_iter()
        .filter_map(|property| match property {
            Some(Some(value)) => token(v, inner, value),
            Some(None) => None,
            None => Some(Token::Unknown),
        })
        .collect()
}

fn token<'a>(
    v: &QueueVisitor<'a>,
    inner: &'a Expression<'a>,
    value: &'a Expression<'a>,
) -> Option<Token> {
    let (id, member) = match value.get_inner_expression() {
        Expression::Identifier(id) => (id, false),
        Expression::StaticMemberExpression(m)
            if matches!(m.property.name.as_str(), "id" | "deduplicationId") =>
        {
            let Expression::Identifier(id) = m.object.get_inner_expression() else {
                return Some(Token::Unknown);
            };
            (id, true)
        }
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) => return None,
        _ => return Some(Token::Unknown),
    };
    let params = match inner.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => &f.params,
        Expression::FunctionExpression(f) => &f.params,
        _ => return Some(Token::Unknown),
    };
    let symbol = referenced_symbol(v, id);
    for (i, param) in params.items.iter().enumerate() {
        if let BindingPattern::BindingIdentifier(binding) = &param.pattern {
            if binding.symbol_id.get() == symbol && body::stable(v.scoping?, binding) {
                return Some(if member {
                    Token::Job(i)
                } else {
                    Token::Argument(i)
                });
            }
        }
    }
    Some(Token::Unknown)
}
