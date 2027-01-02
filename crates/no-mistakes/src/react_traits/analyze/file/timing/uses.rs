//! Every use of a function value needs an explanation. Record values consumed
//! by a known construct before walking its children. Any other use in a
//! reachable body can invoke the value, including JSX render props and children.
use super::Timing;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, JSXAttributeItem, JSXAttributeValue, JSXElementName,
    JSXOpeningElement, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::{GetSpan, Span};

impl<'a> Timing<'a> {
    pub(super) fn handled(&mut self, value: &Expression<'_>) {
        self.handled.insert(value.get_inner_expression().span());
    }

    pub(super) fn deferred_props(&mut self, elem: &'a JSXOpeningElement<'a>) {
        let tag = match &elem.name {
            JSXElementName::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        };
        for item in &elem.attributes {
            let JSXAttributeItem::Attribute(attr) = item else {
                continue;
            };
            let Some(JSXAttributeValue::ExpressionContainer(container)) = &attr.value else {
                continue;
            };
            let Some(value) = container.expression.as_expression() else {
                continue;
            };
            let name = attr.name.get_identifier().name.as_str();
            if tag.is_some() && name.starts_with("on") {
                self.events.insert(value.get_inner_expression().span());
                self.defer(value);
            } else if matches!(
                (tag, name),
                (Some(_), "ref")
                    | (Some("form"), "action")
                    | (Some("button" | "input"), "formAction")
            ) {
                self.defer(value);
            } else if let Some(owner) = self.owner {
                self.handled(value);
                self.unknown.entry(owner).or_default().push(value);
            }
        }
    }

    // Dependency values are compared by identity. Still walk every expression
    // because constructing the array can itself invoke a function.
    pub(super) fn hook_dependencies(&mut self, call: &'a CallExpression<'a>) {
        let Some(Expression::ArrayExpression(deps)) = call
            .arguments
            .get(1)
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        else {
            return;
        };
        if matches!(
            crate::react_traits::analyze::components::react_callee_name(&call.callee),
            Some(
                "useEffect" | "useLayoutEffect" | "useInsertionEffect" | "useCallback" | "useMemo"
            )
        ) {
            for element in &deps.elements {
                if let Some(value) = element.as_expression() {
                    self.defer(value);
                }
            }
        }
    }

    pub(super) fn object(&mut self, object: &'a ObjectExpression<'a>) {
        self.parents.insert(object.span, self.owner);
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(property) = property {
                if let Some(key) = property.key.static_name() {
                    if let Some(name) = key.as_str() {
                        self.handled(&property.value);
                        self.members
                            .entry(object.span)
                            .or_default()
                            .insert(name.to_string(), &property.value);
                    }
                }
            }
        }
    }

    pub(super) fn usage(&mut self, value: &'a Expression<'a>) {
        let Some(owner) = self.owner else { return };
        if let Expression::StaticMemberExpression(member) = value {
            self.references
                .entry(member.property.name.as_str())
                .or_default()
                .push(member.span);
            self.handled(&member.object);
        }
        if matches!(
            value,
            Expression::Identifier(_)
                | Expression::ArrowFunctionExpression(_)
                | Expression::FunctionExpression(_)
                | Expression::ObjectExpression(_)
                | Expression::StaticMemberExpression(_)
        ) && !self.handled.contains(&value.span())
        {
            self.unknown.entry(owner).or_default().push(value);
        }
    }

    pub(super) fn returned(&mut self, owner: Span, value: &'a Expression<'a>) {
        self.handled(value);
        self.returns.entry(owner).or_default().push(value);
    }

    pub(super) fn register_method(&mut self, method: &oxc_ast::ast::MethodDefinition<'_>) {
        if method.r#static {
            return;
        }
        if let (Some(class), Some(key)) = (self.class, method.key.static_name()) {
            if let Some(name) = key.as_str() {
                self.methods
                    .push((class, name.to_owned(), method.value.span));
            }
        }
        if let Some(class) = self.class {
            if method.key.is_specific_static_name("constructor") {
                self.constructor_entry(class, method.value.span);
                for (index, param) in method.value.params.items.iter().enumerate() {
                    if param.accessibility.is_some() || param.readonly || param.r#override {
                        let name = param
                            .pattern
                            .get_binding_identifier()
                            .map(|id| id.name.to_string());
                        self.record_ctor_member(class, name, super::ctor::CtorMember::Param(index));
                    }
                }
            } else if method.key.is_specific_static_name("render") {
                self.renders
                    .entry(class)
                    .or_default()
                    .push(method.value.span);
            }
        }
    }

    pub(super) fn register_class(&mut self, class: &'a oxc_ast::ast::Class<'a>) {
        self.instances.classes.insert(class.span, class);
        if let Some(base) = &class.heritage {
            self.handled(&base.expression);
        }
        self.parents.insert(class.span, self.owner);
        if !class.is_expression() {
            if let Some(id) = &class.id {
                if let Some(&block) = self
                    .blocks
                    .last()
                    .filter(|block| self.owner.is_some_and(|o| o.contains_inclusive(**block)))
                {
                    self.locals.push((block, id.name.as_str(), class.span));
                } else {
                    self.bindings
                        .insert((self.owner, id.name.as_str()), class.span);
                }
            }
        }
    }

    pub(super) fn declare(&mut self, name: &'a str, init: &'a Expression<'a>) {
        let init = init.get_inner_expression();
        let value = match init {
            Expression::CallExpression(call)
                if crate::react_traits::analyze::components::react_callee_name(&call.callee)
                    == Some("useCallback") =>
            {
                call.arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .map(Expression::get_inner_expression)
                    .unwrap_or(init)
            }
            _ => init,
        };
        if let Some(&block) = self
            .blocks
            .last()
            .filter(|block| self.owner.is_some_and(|o| o.contains_inclusive(**block)))
        {
            self.handled(value);
            self.locals.push((block, name, value.span()));
            self.initializers.insert(value.span(), (self.owner, value));
        } else {
            self.bind(name, value);
        }
    }
}
