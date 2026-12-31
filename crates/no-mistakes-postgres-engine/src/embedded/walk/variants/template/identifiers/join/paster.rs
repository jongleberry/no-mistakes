//! A callback pasting items and index-dependent literal text.
use super::super::{piece, resolve::plain_value, unwrap_ts_wrappers, Expression, Recovered};
#[path = "render.rs"]
mod render;
use crate::embedded::walk::closed_values::domains::subsets::Local;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{Argument, ArrowFunctionExpression, BindingPattern};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) struct Paster {
    pieces: Vec<Recovered>,
    holes: Vec<Option<(Recovered, Recovered)>>,
}

/// `list.map(callback).join('sep')` as `(list, callback, sep, start)`.
pub(in crate::embedded::walk) fn mapped_join<'e, 'a>(
    expr: &'e Expression<'a>,
) -> Option<(&'e str, &'e Argument<'a>, String, u32)> {
    let (object, separator, start) = join_parts(expr)?;
    let (list, callback) = mapping(object)?;
    Some((list, callback, separator, start))
}

pub(super) fn join_parts<'e, 'a>(
    expr: &'e Expression<'a>,
) -> Option<(&'e Expression<'a>, String, u32)> {
    let Expression::CallExpression(join) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&join.callee) else {
        return None;
    };
    let [Argument::StringLiteral(separator)] = join.arguments.as_slice() else {
        return None;
    };
    (!join.optional && !member.optional && member.property.name == "join").then(|| {
        (
            unwrap_ts_wrappers(&member.object),
            js_literal(separator).into_owned(),
            join.span.start,
        )
    })
}

pub(super) fn mapping<'e, 'a>(expr: &'e Expression<'a>) -> Option<(&'e str, &'e Argument<'a>)> {
    let Expression::CallExpression(map) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::StaticMemberExpression(source) = unwrap_ts_wrappers(&map.callee) else {
        return None;
    };
    let Expression::Identifier(list) = unwrap_ts_wrappers(&source.object) else {
        return None;
    };
    let [callback] = map.arguments.as_slice() else {
        return None;
    };
    (!map.optional && !source.optional && source.property.name == "map")
        .then_some((list.name.as_str(), callback))
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn paster(
        &self,
        callback: &ArrowFunctionExpression<'_>,
    ) -> Option<Paster> {
        let (parameter, rest) = callback.params.items.split_first()?;
        if rest.len() > 1 || rest.iter().any(|p| p.initializer.is_some()) {
            return None;
        }
        let index = rest
            .first()
            .and_then(|p| p.pattern.get_binding_identifier());
        let BindingPattern::BindingIdentifier(item) = &parameter.pattern else {
            return None;
        };
        let Expression::TemplateLiteral(body) = unwrap_ts_wrappers(callback.body.as_expression()?)
        else {
            return None;
        };
        if callback.r#async
            || callback.params.rest.is_some()
            || parameter.initializer.is_some()
            || (!rest.is_empty() && index.is_none_or(|i| i.name == item.name))
        {
            return None;
        }
        let mut holes = Vec::new();
        for hole in &body.expressions {
            match unwrap_ts_wrappers(hole) {
                Expression::Identifier(id) if id.name == item.name => holes.push(None),
                Expression::ConditionalExpression(branch) => {
                    let Expression::BinaryExpression(test) = unwrap_ts_wrappers(&branch.test)
                    else {
                        return None;
                    };
                    if test.operator != oxc_ast::ast::BinaryOperator::StrictEquality
                        || !matches!(&test.left,Expression::Identifier(id) if id.name==index?.name)
                        || !matches!(&test.right,Expression::NumericLiteral(n) if n.value==0.0)
                    {
                        return None;
                    }
                    let literal = |expr: &Expression<'_>| {
                        let Expression::StringLiteral(s) = expr else {
                            return None;
                        };
                        let value = s.value.as_str()?;
                        if !plain_value(value) {
                            return None;
                        }
                        let mut result = piece::member(self, Some(&s.span), s.span.start, value);
                        result.sql = value.to_owned();
                        Some(result)
                    };
                    holes.push(Some((
                        literal(&branch.consequent)?,
                        literal(&branch.alternate)?,
                    )));
                }
                _ => return None,
            }
        }
        Some(Paster {
            holes,
            pieces: body
                .quasis
                .iter()
                .map(|quasi| piece::quasi(self, quasi))
                .collect(),
        })
    }

    /// `list.map(paster).join('sep')` over a filtered local list: one text per
    /// subset the filter can keep, all decided by the list's declaration.
    pub(in crate::embedded::walk) fn subset_join(
        &self,
        expr: &Expression<'_>,
    ) -> Option<Vec<Recovered>> {
        let (list, callback, separator, start) = mapped_join(expr)?;
        let Local::Subsets(declaration, subsets) = self.local_value(list)? else {
            return None;
        };
        let inline;
        let paster = match callback {
            Argument::ArrowFunctionExpression(arrow) => {
                inline = self.paster(arrow)?;
                &inline
            }
            Argument::Identifier(name) => match self.local_value(&name.name)? {
                Local::Paster(paster) => paster,
                _ => return None,
            },
            _ => return None,
        };
        let line =
            no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(self.source, start as usize);
        let choice = u64::from(*declaration) | (1 << 63);
        subsets
            .iter()
            .enumerate()
            .map(|(index, members)| {
                let mut text = paster.join(members, &separator, start, line)?;
                text.choices = vec![(choice, index as u32)];
                text.fragment = false;
                Some(text)
            })
            .collect()
    }
}
