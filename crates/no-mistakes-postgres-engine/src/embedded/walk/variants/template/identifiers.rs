//! Count independent decisions before materializing any SQL. A projection
//! and a conditional over the same row both use the same mixed-radix digit.
use super::{piece, unwrap_ts_wrappers, Expression, GetSpan, ScopeVisitor};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use oxc_ast::ast::BinaryOperator;

const LIMIT: usize = 64;

struct Hole {
    arms: Vec<oxc_span::Span>,
    stride: usize,
    count: usize,
    values: Vec<String>,
    label: Option<String>,
    typed: bool,
    // A conditional's key values before they map to arm text. They label the
    // member only when no interpolated identifier already does.
    keys: Option<(String, Vec<String>)>,
}

pub(in crate::embedded::walk) fn expand(
    visitor: &ScopeVisitor<'_>,
    arg: &Expression<'_>,
    call: &mut EmbeddedSqlCall,
) -> bool {
    let Expression::TemplateLiteral(t) = unwrap_ts_wrappers(arg) else {
        return false;
    };
    let mut dimensions = std::collections::BTreeMap::new();
    let mut count = 1usize;
    let mut holes = Vec::new();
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
        let Some(column) = visitor.domain_column(target) else {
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
        let stride = *dimensions.entry(column.id).or_insert_with(|| {
            let stride = count;
            count = count.saturating_mul(column.count);
            stride
        });
        let mut values = column.values;
        if values.iter().any(|v| {
            (conditional.is_none() && v.is_empty())
                || v.contains('\0')
                || crate::embedded::helpers::sentinel::contains(v)
        }) {
            return false;
        }
        let mut arms = Vec::new();
        let mut keys = None;
        let label = if let Some(c) = conditional {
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
            let span = target.span();
            keys = Some((
                visitor.source[span.start as usize..span.end as usize].to_owned(),
                values.clone(),
            ));
            let Some(key) = key.value.as_str() else {
                return false;
            };
            for value in &mut values {
                let matched = value == key;
                let branch = if matched == (b.operator == BinaryOperator::StrictEquality) {
                    yes
                } else {
                    no
                };
                let Some(text) = branch.value.as_str() else {
                    return false;
                };
                arms.push(branch.span);
                *value = text.to_owned();
            }
            None
        } else {
            let span = target.span();
            Some(visitor.source[span.start as usize..span.end as usize].to_owned())
        };
        holes.push(Hole {
            arms,
            stride,
            count: column.count,
            values,
            label,
            typed: column.typed,
            keys,
        });
    }
    // A template whose only holes are conditionals still expands per member:
    // the guard's whole point is deciding them one value at a time.
    if holes.is_empty() {
        return false;
    }
    let plain_labels = holes.iter().any(|h| h.label.is_some());
    call.kind = EmbeddedSqlKind::Dynamic;
    call.variants.clear();
    if count > LIMIT {
        call.identifier_failure = Some(format!(
            "identifier expansion has {count} members (limit {LIMIT})"
        ));
        call.sql_text = None;
        return true;
    }
    let pieces = t
        .quasis
        .iter()
        .map(|q| piece::quasi(visitor, q))
        .collect::<Vec<_>>();
    for index in 0..count {
        let mut sql = pieces[0].clone();
        let mut labels = Vec::new();
        for (i, hole) in holes.iter().enumerate() {
            let member = index / hole.stride % hole.count;
            let value = &hole.values[member];
            let keyed = match (&hole.label, &hole.keys) {
                (Some(name), _) => Some((name, value)),
                (None, Some((name, keys))) if !plain_labels => Some((name, &keys[member])),
                _ => None,
            };
            if let Some((name, member_value)) = keyed {
                let label = format!("{name} = '{member_value}'");
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
            let mut fragment = piece::member(
                visitor,
                hole.arms.get(member),
                t.expressions[i].span().start,
                value,
            );
            fragment.sql = value.clone();
            sql.append_sql(&fragment);
            sql.append_sql(&pieces[i + 1]);
            sql.type_annotation |= hole.typed;
        }
        sql.closed_domain = true;
        call.variants.push(sql.publish());
        call.identifier_members.push(labels.join(", "));
    }
    true
}
