use super::{
    matches_key, ClassElement, Expression, MethodDefinitionKind, ObjectMethodKind,
    ObjectPropertyKind, References,
};

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn check_write(
        &mut self,
        target: &oxc_ast::ast::SimpleAssignmentTarget<'ast>,
    ) {
        if self.execution.deferred() {
            return;
        }
        if let Some(member) = target.as_member_expression() {
            self.setter(
                member.object(),
                member.static_property_name().and_then(|name| name.as_str()),
            );
        }
    }

    pub(in crate::test_flow::containers) fn assign_keys(
        &mut self,
        target: &Expression<'ast>,
        sources: &[oxc_ast::ast::Argument<'ast>],
    ) {
        for source in sources {
            let Some(Expression::ObjectExpression(object)) =
                source.as_expression().map(Expression::get_inner_expression)
            else {
                self.setter(target, None);
                continue;
            };
            for item in &object.properties {
                let name = match item {
                    ObjectPropertyKind::ObjectProperty(field) => field.key.static_name(),
                    ObjectPropertyKind::MethodProperty(method) => method.key.static_name(),
                    ObjectPropertyKind::SpreadProperty(_) => None,
                };
                self.setter(target, name.as_ref().and_then(|name| name.as_str()));
            }
        }
    }

    pub(in crate::test_flow::containers) fn setter(
        &mut self,
        receiver: &Expression<'ast>,
        key: Option<&str>,
    ) {
        let mut base = receiver.get_inner_expression();
        if base.is_member_expression() {
            let mut path = vec![key];
            while let Some(member) = base.as_member_expression() {
                path.push(member.static_property_name().and_then(|name| name.as_str()));
                base = member.object().get_inner_expression();
            }
            if matches!(base, Expression::Identifier(_)) {
                self.record_target(base);
            } else {
                self.member_path(base, &path, super::Access::Write);
            }
            return;
        }
        match base {
            Expression::ObjectExpression(object) => {
                self.object_setter(&object.properties, key);
            }
            Expression::ClassExpression(class) => {
                for item in &class.body.body {
                    if let ClassElement::MethodDefinition(method) = item {
                        if method.r#static
                            && method.kind == MethodDefinitionKind::Set
                            && matches_key(&method.key, key)
                        {
                            self.method_target(&method.value);
                        }
                    }
                }
            }
            _ => self.record_target(receiver),
        }
    }

    fn object_setter(&mut self, properties: &[ObjectPropertyKind<'ast>], key: Option<&str>) {
        let mut prototype = None;
        for property in effective_accessors(properties) {
            if let ObjectPropertyKind::ObjectProperty(field) = property {
                if !field.key.is_computed()
                    && !field.shorthand
                    && field.key.is_specific_static_name("__proto__")
                {
                    prototype = Some(&field.value);
                }
            }
            if let ObjectPropertyKind::MethodProperty(method) = property {
                if method.kind == ObjectMethodKind::Set && matches_key(&method.key, key) {
                    self.method_target(&method.value);
                }
            }
        }
        if let Some(parent) = prototype.filter(|_| !shadows(properties, key)) {
            self.setter(parent, key);
        }
    }
}

pub(super) fn shadows(properties: &[ObjectPropertyKind<'_>], key: Option<&str>) -> bool {
    key.is_some_and(|key| {
        properties.iter().any(|item| match item {
            ObjectPropertyKind::MethodProperty(method) => method.key.is_specific_static_name(key),
            ObjectPropertyKind::ObjectProperty(field) => {
                field.key.is_specific_static_name(key)
                    && (key != "__proto__" || field.key.is_computed() || field.shorthand)
            }
            _ => false,
        })
    })
}

// A data definition replaces both halves of an accessor. A later setter
// preserves a getter (and vice versa), unless copied as data by a spread.
pub(in crate::test_flow::containers) fn effective_accessors<'a, 'ast>(
    properties: &'a [ObjectPropertyKind<'ast>],
) -> impl Iterator<Item = &'a ObjectPropertyKind<'ast>> {
    properties
        .iter()
        .enumerate()
        .filter_map(move |(index, item)| {
            let ObjectPropertyKind::MethodProperty(method) = item else {
                return Some(item);
            };
            if method.kind == ObjectMethodKind::Method {
                return Some(item);
            }
            let Some(name) = method.key.static_name() else {
                return Some(item);
            };
            let replaced = name.as_str().is_some_and(|key| {
                properties[index + 1..]
                    .iter()
                    .any(|later| replaces(later, key, method.kind))
            });
            (!replaced).then_some(item)
        })
}

fn replaces(later: &ObjectPropertyKind<'_>, key: &str, kind: ObjectMethodKind) -> bool {
    match later {
        ObjectPropertyKind::MethodProperty(next) => {
            (next.kind == kind || next.kind == ObjectMethodKind::Method)
                && next.key.is_specific_static_name(key)
        }
        ObjectPropertyKind::SpreadProperty(spread) => matches!(
            spread.argument.get_inner_expression(),
            Expression::ObjectExpression(object) if shadows(&object.properties, Some(key))
        ),
        ObjectPropertyKind::ObjectProperty(_) => shadows(std::slice::from_ref(later), Some(key)),
    }
}
