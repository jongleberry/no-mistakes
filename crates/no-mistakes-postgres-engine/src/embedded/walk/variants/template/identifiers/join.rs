//! `list.map((item) => `..${item}..`).join('sep')` over an imported list. The
//! text waits for the list's members; the callback may only paste the member.
use super::{piece, unwrap_ts_wrappers, Expression, Recovered, ScopeVisitor};
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::ImportedLiterals;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{Argument, BindingPattern};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Join {
    pub(super) list: List,
    pieces: Vec<Recovered>,
    separator: String,
    start: u32,
}

pub(super) fn classify(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<Join> {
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
    let [Argument::ArrowFunctionExpression(callback)] = map.arguments.as_slice() else {
        return None;
    };
    if join.optional
        || map.optional
        || member.optional
        || source.optional
        || member.property.name != "join"
        || source.property.name != "map"
        || callback.r#async
        || callback.params.rest.is_some()
    {
        return None;
    }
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
    if parameter.initializer.is_some() || !pastes_item {
        return None;
    }
    Some(Join {
        list: visitor.imported_list(list.name.as_str())?,
        pieces: body
            .quasis
            .iter()
            .map(|quasi| piece::quasi(visitor, quasi))
            .collect(),
        separator: js_literal(separator).into_owned(),
        start: join.span.start,
    })
}

impl Join {
    /// The joined text, or `None` while the list's members stay unproven.
    pub(super) fn render(&self, imports: &ImportedLiterals) -> Option<Recovered> {
        let values = self.list.resolve(imports)?;
        if values.len() > super::LIMIT
            || values
                .iter()
                .any(|value| !super::resolve::plain_value(value))
        {
            return None;
        }
        let mut text = self.pieces[0].clone();
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                text.append_sql(&self.fixed(&self.separator));
                text.append_sql(&self.pieces[0]);
            }
            for piece in &self.pieces[1..] {
                text.append_sql(&self.fixed(value));
                text.append_sql(piece);
            }
        }
        Some(text)
    }

    fn fixed(&self, value: &str) -> Recovered {
        let mut fragment = self.pieces[0].clone();
        fragment.sql = value.to_owned();
        fragment.origins = vec![self.start; value.len()];
        fragment.positions = Vec::new();
        fragment
    }
}
