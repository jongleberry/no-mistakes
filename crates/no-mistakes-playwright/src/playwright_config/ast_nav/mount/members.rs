use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression};
use oxc_span::GetSpan;

/// Resolve only the selected branch. A sibling may belong to a different deployment.
pub(super) fn selected<'a>(
    program: &'a super::Program<'a>,
    mut value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &BTreeSet<String>,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        if !seen.insert((inner.span().start, inner.span().end)) {
            return None;
        }
        if let Some(member) = inner.as_member_expression() {
            keys.push(member.static_property_name().and_then(|key| key.as_str()));
            value = member.object();
            continue;
        }
        match inner {
            Expression::Identifier(id) => {
                if written.contains(id.name.as_str()) {
                    *evidence = Some(id.span.start);
                    return None;
                }
                value = bindings.get(id.name.as_str())?;
            }
            Expression::ObjectExpression(object) => {
                let Some(key) = keys.pop()? else {
                    *evidence = possible(object, super::Evidence::new(program, bindings, written));
                    return None;
                };
                value = match lookup(object, bindings, key) {
                    Property::Value(property, _) => &property.value,
                    Property::Absent => return None,
                    Property::Unknown(span) | Property::Accessor(span) => {
                        *evidence = Some(span.start);
                        return None;
                    }
                };
                if keys.is_empty() {
                    return Some(value);
                }
            }
            _ => return None,
        }
    }
}

fn possible<'a>(
    object: &'a super::ObjectExpression<'a>,
    visitor: super::Evidence<'_, 'a>,
) -> Option<u32> {
    object
        .properties
        .iter()
        .find_map(|property| match property {
            oxc_ast::ast::ObjectPropertyKind::ObjectProperty(entry) => visitor.result(&entry.value),
            oxc_ast::ast::ObjectPropertyKind::MethodProperty(method) => method
                .value
                .body
                .as_deref()
                .and_then(|body| visitor.block(body)),
            oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) => Some(spread.span.start),
        })
}
