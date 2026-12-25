//! A callback that only pastes its item into fixed text.
use super::super::{piece, resolve::plain_value, unwrap_ts_wrappers, Expression, Recovered};
use crate::embedded::source_positions::pin_unmapped;
use crate::embedded::walk::closed_values::domains::subsets::Local;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{Argument, ArrowFunctionExpression, BindingPattern};
use oxc_span::GetSpan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) struct Paster {
    pieces: Vec<Recovered>,
}

/// `list.map(callback).join('sep')` as `(list, callback, sep, start)`.
pub(super) fn mapped_join<'e, 'a>(
    expr: &'e Expression<'a>,
) -> Option<(&'e str, &'e Argument<'a>, String, u32)> {
    let Expression::CallExpression(join) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&join.callee) else {
        return None;
    };
    let [Argument::StringLiteral(separator)] = join.arguments.as_slice() else {
        return None;
    };
    let Expression::CallExpression(map) = unwrap_ts_wrappers(&member.object) else {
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
    (!join.optional
        && !map.optional
        && !member.optional
        && !source.optional
        && member.property.name == "join"
        && source.property.name == "map")
        .then(|| {
            let separator = js_literal(separator).into_owned();
            (list.name.as_str(), callback, separator, join.span().start)
        })
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn paster(
        &self,
        callback: &ArrowFunctionExpression<'_>,
    ) -> Option<Paster> {
        let [parameter] = callback.params.items.as_slice() else {
            return None;
        };
        let BindingPattern::BindingIdentifier(item) = &parameter.pattern else {
            return None;
        };
        let Expression::TemplateLiteral(body) = unwrap_ts_wrappers(callback.body.as_expression()?)
        else {
            return None;
        };
        let pastes_item = body.expressions.iter().all(|hole| {
            matches!(unwrap_ts_wrappers(hole), Expression::Identifier(id) if id.name == item.name)
        });
        (!callback.r#async
            && callback.params.rest.is_none()
            && parameter.initializer.is_none()
            && pastes_item)
            .then(|| Paster {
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

impl Paster {
    pub(super) fn join(
        &self,
        values: &[String],
        separator: &str,
        start: u32,
        line: u32,
    ) -> Option<Recovered> {
        if !values.iter().all(|value| plain_value(value)) {
            return None;
        }
        let fixed = |value: &str| {
            let mut fragment = self.pieces[0].clone();
            fragment.line = line;
            fragment.sql = value.to_owned();
            fragment.origins = vec![start; value.len()];
            fragment.positions = Vec::new();
            pin_unmapped(&mut fragment.positions, value, line);
            fragment
        };
        let mut text = if values.is_empty() {
            fixed("")
        } else {
            self.pieces[0].clone()
        };
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                text.append_sql(&fixed(separator));
                text.append_sql(&self.pieces[0]);
            }
            for piece in &self.pieces[1..] {
                text.append_sql(&fixed(value));
                text.append_sql(piece);
            }
        }
        Some(text)
    }
}
