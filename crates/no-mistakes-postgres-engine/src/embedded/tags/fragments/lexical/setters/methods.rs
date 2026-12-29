//! Keep method effects scoped to the lexical receiver. An instance uses
//! the class prototype, while a static call uses the class itself.
use super::{unwrap_ts_wrappers, Binding, FragmentBindings, Key, Read};
use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Expression, MethodDefinitionKind, VariableDeclarator,
};

impl FragmentBindings {
    pub(in crate::embedded::tags::fragments::lexical) fn class_setters(
        &mut self,
        class: &Class<'_>,
    ) {
        let Some(id) = &class.id else { return };
        let owner = self.declaration(id.span.start);
        for element in &class.body.body {
            let ClassElement::MethodDefinition(method) = element else {
                continue;
            };
            let callee = match method.kind {
                MethodDefinitionKind::Constructor => owner.clone(),
                MethodDefinitionKind::Method => {
                    let Some(name) = super::property_key_name(&method.key) else {
                        continue;
                    };
                    let receiver = if method.r#static {
                        owner.clone()
                    } else {
                        owner.clone().property("prototype")
                    };
                    receiver.property(&name)
                }
                _ => continue,
            };
            self.setter_parameters(callee, &method.value.params);
        }
    }

    pub(in crate::embedded::tags::fragments::lexical) fn setter_instance(
        &mut self,
        var: &VariableDeclarator<'_>,
    ) {
        let BindingPattern::BindingIdentifier(id) = &var.id else {
            return;
        };
        let Some(Expression::NewExpression(new)) = var.init.as_ref().map(unwrap_ts_wrappers) else {
            return;
        };
        if let Some(class) = self.setter_callee(&new.callee) {
            self.calls
                .instances
                .insert(self.declaration(id.span.start), class);
        }
    }

    pub(in crate::embedded::tags::fragments::lexical) fn setter_callee(
        &self,
        expr: &Expression<'_>,
    ) -> Option<Binding> {
        if let Some(member) = expr.as_member_expression() {
            if let Expression::NewExpression(new) = unwrap_ts_wrappers(member.object()) {
                return Some(
                    self.setter_callee(&new.callee)?
                        .property("prototype")
                        .property(member.static_property_name()?.as_str()?),
                );
            }
        }
        let read = Read::of(expr)?;
        let name = self.key(&read).1;
        (!read.called
            && matches!(name.root(), Binding::Local(_))
            && !self.imported.contains(name.root()))
        .then_some(name)
    }

    pub(super) fn setter_receiver(&self, callee: &Binding) -> Option<Key> {
        let (_, target) = self.receiver((false, callee.clone()))?;
        let Binding::Property(owner, field) = target else {
            return Some((false, target));
        };
        let (_, mut receiver) = self.receiver((false, *owner))?;
        if let Some(class) = self.calls.instances.get(&receiver) {
            receiver = self
                .receiver((false, class.clone()))?
                .1
                .property("prototype");
        }
        Some((false, receiver.property(&field)))
    }
}
