use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression};
use crate::playwright_config::writes::MountWrites;
use oxc_span::GetSpan;

/// Resolve only the selected branch. A sibling may belong to a different deployment.
pub(super) fn selected<'a>(
    visitor: &super::Evidence<'_, 'a>,
    mut value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        if let Some(start) = super::commonjs::module_load(inner) {
            *evidence = Some(start);
            return None;
        }
        if !seen.insert((inner.span().start, inner.span().end)) {
            return None;
        }
        if let Some(member) = inner.as_member_expression() {
            keys.push(member.static_property_name().and_then(|key| key.as_str()));
            value = member.object();
            continue;
        }
        match inner {
            Expression::AwaitExpression(wait) => value = &wait.argument,
            Expression::Identifier(id) => {
                if written.contains(id.name.as_str()) || written.overlaps(id.name.as_str(), &keys) {
                    *evidence = Some(id.span.start);
                    return None;
                }
                value = bindings.get(id.name.as_str())?;
            }
            Expression::ObjectExpression(object) => {
                let Some(key) = keys.pop()? else {
                    *evidence = visitor.possible(object);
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
