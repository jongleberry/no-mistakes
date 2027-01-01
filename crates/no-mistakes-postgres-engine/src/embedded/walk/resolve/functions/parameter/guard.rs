use super::super::ScopeVisitor;
use super::{
    fragment, unwrap_ts_wrappers, BindingPattern, Expression, FormalParameters, HashSet,
    ParameterBuilder, ParameterFragment, Statement,
};
use oxc_ast::ast::{IfStatement, ObjectPropertyKind, PropertyKey};

pub(super) struct Guard {
    pub index: usize,
    site: u32,
    field: String,
}

// Only a trailing optional parameter without a default is known to be
// absent when omitted. A direct object literal is always truthy.
pub(super) fn summarize(
    branch: &IfStatement<'_>,
    params: &FormalParameters<'_>,
    aliases: &HashSet<&str>,
    index: usize,
) -> Option<Guard> {
    let [_, option] = params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(name) = &option.pattern else {
        return None;
    };
    let Expression::Identifier(test) = unwrap_ts_wrappers(&branch.test) else {
        return None;
    };
    if !option.optional
        || option.initializer.is_some()
        || test.name != name.name
        || aliases.contains(name.name.as_str())
        || branch.alternate.is_some()
    {
        return None;
    }
    let body = match &branch.consequent {
        Statement::BlockStatement(block) if block.body.len() == 1 => &block.body[0],
        body => body,
    };
    let Statement::ExpressionStatement(stmt) = body else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&stmt.expression) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) =
        unwrap_ts_wrappers(fragment::argument(call, aliases)?)
    else {
        return None;
    };
    let Expression::Identifier(receiver) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    (receiver.name == name.name && !member.optional).then(|| Guard {
        index,
        site: call.span.start,
        field: member.property.name.to_string(),
    })
}

impl ParameterBuilder {
    pub(in crate::embedded::walk) fn fragments_for<'a>(
        &'a self,
        call: &oxc_ast::ast::CallExpression<'_>,
        visitor: &ScopeVisitor<'_>,
    ) -> Option<std::borrow::Cow<'a, [ParameterFragment]>> {
        if self.guards.is_empty() || call.arguments.len() == 1 {
            return Some(std::borrow::Cow::Borrowed(&self.fragments));
        }
        let Expression::ObjectExpression(object) =
            unwrap_ts_wrappers(call.arguments.get(1)?.as_expression()?)
        else {
            return None;
        };
        let mut fields = std::collections::HashMap::new();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = property else {
                return None;
            };
            if prop.key.is_computed() {
                return None;
            }
            let PropertyKey::StaticIdentifier(key) = &prop.key else {
                return None;
            };
            let key = key.name.as_str();
            if key == "__proto__"
                || fields
                    .insert(key, fragment::literal(&prop.value, visitor)?)
                    .is_some()
            {
                return None;
            }
        }
        let mut result = self.fragments.clone();
        for (offset, guard) in self.guards.iter().enumerate() {
            let mut part = fields.get(guard.field.as_str())?.clone();
            part.append_site = guard.site;
            result.insert(guard.index + offset, part);
        }
        Some(std::borrow::Cow::Owned(result))
    }
}
