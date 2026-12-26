use super::{lookup, resolve, BTreeMap, BTreeSet, Expression, Property};
use oxc_span::GetSpan;

/// An absent own property or a hole supplies undefined to a parameter.
/// Keep the original expression when the selection is not decidable.
pub(in super::super) fn supplied<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: Option<&crate::playwright_config::writes::MountWrites>,
) -> Option<&'a Expression<'a>> {
    let original = resolve(value, bindings);
    let mut inner = original;
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        if let Some(member) = inner.as_member_expression() {
            if !seen.insert(member.span().end) {
                return Some(original);
            }
            let name = if let Expression::ComputedMemberExpression(index) = inner {
                match resolve(&index.expression, bindings) {
                    Expression::StringLiteral(lit) => lit.value.as_str().map(str::to_owned),
                    Expression::NumericLiteral(lit) => Some(lit.value.to_string()),
                    _ => None,
                }
            } else {
                member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .map(str::to_owned)
            };
            let Some(key) = name else {
                return Some(original);
            };
            keys.push(Some(key));
            inner = resolve(member.object(), bindings);
            continue;
        }
        // A later assignment can supply a member absent from its initializer.
        // Leave the expression intact for ordinary path-sensitive evaluation.
        if !keys.is_empty()
            && written.is_some_and(|writes| writes.changed_initializer(inner.span().start, &keys))
        {
            return Some(original);
        }
        let Some(Some(key)) = keys.pop() else {
            return (!inner.is_undefined() && !inner.is_void()).then_some(original);
        };
        let selected = match inner {
            Expression::ObjectExpression(object) => match lookup(object, bindings, &key) {
                Property::Absent => return None,
                Property::Value(entry, _) => &entry.value,
                _ => return Some(original),
            },
            Expression::ArrayExpression(_) => {
                let Ok(index) = key.parse::<usize>() else {
                    return Some(original);
                };
                let array = super::super::arguments::array(inner, bindings);
                if array.incomplete && index >= array.values.len() {
                    return Some(original);
                }
                array.values.get(index).copied().flatten()?
            }
            _ => return Some(original),
        };
        inner = resolve(selected, bindings);
    }
}
/// Destructuring uses the initializer only for a missing or undefined value.
pub(super) fn selected<'a>(
    pattern: &'a super::BindingPattern<'a>,
    value: Option<&'a Expression<'a>>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: Option<&super::MountWrites>,
) -> Option<(&'a super::BindingPattern<'a>, &'a Expression<'a>)> {
    if let super::BindingPattern::AssignmentPattern(default) = pattern {
        let supplied = value.and_then(|expr| supplied(expr, bindings, written));
        return Some((&default.left, supplied.unwrap_or(&default.right)));
    }
    Some((pattern, value?))
}
