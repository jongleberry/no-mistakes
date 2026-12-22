//! Count independent decisions before materializing any SQL. A projection
//! and a conditional over the same row both use the same mixed-radix digit.
use super::{piece, unwrap_ts_wrappers, Expression, GetSpan, ScopeVisitor};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use oxc_ast::ast::BinaryOperator;

const LIMIT: usize = 64;

use super::Recovered;
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::ImportKind;
use no_mistakes_ts_facts::derived_arrays::StrPart;
mod render;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pieces: Vec<Recovered>,
    inputs: Vec<Input>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Input {
    id: u32,
    name: String,
    start: u32,
    base: Recovered,
    values: Vec<String>,
    deferred_values: Option<Vec<Vec<StrPart>>>,
    allow_empty: bool,
    count: usize,
    typed: bool,
    list: Option<List>,
    condition: Option<Condition>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Condition {
    key: String,
    equal: bool,
    yes: Recovered,
    no: Recovered,
}

pub(in crate::embedded::walk) fn expand(
    visitor: &ScopeVisitor<'_>,
    arg: &Expression<'_>,
    call: &mut EmbeddedSqlCall,
) -> bool {
    let Expression::TemplateLiteral(t) = unwrap_ts_wrappers(arg) else {
        return false;
    };
    let mut inputs = Vec::new();
    for expr in &t.expressions {
        let conditional = match unwrap_ts_wrappers(expr) {
            Expression::ConditionalExpression(c) => Some(c),
            _ => None,
        };
        let target = if let Some(c) = conditional {
            let Expression::BinaryExpression(b) = unwrap_ts_wrappers(&c.test) else {
                return false;
            };
            &b.left
        } else {
            expr
        };
        let (id, values, deferred_values, allow_empty, count, typed, list) =
            if let Some(column) = visitor.domain_column(target) {
                (
                    column.id,
                    column.values,
                    column.deferred,
                    column.allow_empty,
                    column.count,
                    column.typed,
                    None,
                )
            } else if let Some((id, list)) = visitor.deferred_column(target) {
                call.identifier_failure = visitor.missing_identifier(target);
                (id, vec![], None, false, 0, list.find.is_none(), Some(list))
            } else {
                if let Some(reason) = visitor.missing_identifier(target) {
                    call.identifier_failure = Some(reason);
                } else if visitor.loop_depth > 0
                    || matches!(target, Expression::ComputedMemberExpression(_))
                {
                    let span = target.span();
                    let name = &visitor.source[span.start as usize..span.end as usize];
                    call.identifier_failure =
                        Some(format!("cannot prove a closed identifier set for {name}"));
                }
                return false;
            };
        let condition = if let Some(c) = conditional {
            let Expression::BinaryExpression(b) = unwrap_ts_wrappers(&c.test) else {
                return false;
            };
            let (
                Expression::StringLiteral(key),
                Expression::StringLiteral(yes),
                Expression::StringLiteral(no),
            ) = (
                unwrap_ts_wrappers(&b.right),
                unwrap_ts_wrappers(&c.consequent),
                unwrap_ts_wrappers(&c.alternate),
            )
            else {
                return false;
            };
            if !matches!(
                b.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ) {
                return false;
            }
            let arm = |literal: &oxc_ast::ast::StringLiteral<'_>| {
                let value = literal.value.as_str()?;
                let mut part = piece::member(visitor, Some(&literal.span), 0, value);
                part.sql = value.to_owned();
                Some(part)
            };
            let (Some(key), Some(yes), Some(no)) = (key.value.as_str(), arm(yes), arm(no)) else {
                return false;
            };
            Some(Condition {
                key: key.to_owned(),
                equal: b.operator == BinaryOperator::StrictEquality,
                yes,
                no,
            })
        } else {
            None
        };
        let span = target.span();
        let name = visitor.source[span.start as usize..span.end as usize].to_owned();
        let start = expr.span().start;
        inputs.push(Input {
            id,
            name,
            start,
            base: piece::member(visitor, None, start, ""),
            values,
            deferred_values,
            allow_empty,
            count,
            typed,
            list,
            condition,
        });
    }
    if inputs.is_empty() {
        return false;
    }
    let pieces = t.quasis.iter().map(|q| piece::quasi(visitor, q)).collect();
    let template = Template { pieces, inputs };
    if template
        .inputs
        .iter()
        .any(|i| i.list.is_some() || i.deferred_values.is_some())
    {
        call.deferred_template = Some(Box::new(template));
        return false;
    }
    template.render(call, &Default::default())
}

impl Template {
    pub(in crate::embedded::walk) fn requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        for input in &self.inputs {
            if let Some(list) = &input.list {
                uses.push((list.name.clone(), list.kind));
            }
            if let Some(deferred) = &input.deferred_values {
                for parts in deferred {
                    for part in parts {
                        if let StrPart::Import(name) = part {
                            uses.push((name.clone(), ImportKind::Const));
                        }
                    }
                }
            }
        }
    }
}
