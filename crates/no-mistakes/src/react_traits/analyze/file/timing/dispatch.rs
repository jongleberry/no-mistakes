//! A receiver lost at a join may still select a member on a local instance.
//! Keep possible members separate from methods we can actually dispatch to.
use super::{resolve::Arguments, Timing};
use crate::react_traits::analyze::import_table::ImportTable;
use oxc_ast::ast::{Argument, CallExpression, Expression, MemberExpression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::{IsGlobalReference, Scoping};
use oxc_span::Span;

impl<'a> Timing<'a> {
    pub(in super::super) fn collect(
        program: &'a Program<'a>,
        imports: &ImportTable,
        scoping: Option<&Scoping>,
    ) -> Self {
        let mut index = Self::default();
        index.visit_program(program);
        index.constructor_assignments(scoping);
        for (&class, definition) in &index.instances.classes {
            let Some(base) = &definition.heritage else {
                continue;
            };
            let Expression::Identifier(id) = base.expression.get_inner_expression() else {
                continue;
            };
            let name = id.name.as_str();
            if matches!(
                name,
                "Error"
                    | "TypeError"
                    | "RangeError"
                    | "SyntaxError"
                    | "ReferenceError"
                    | "URIError"
                    | "EvalError"
                    | "AggregateError"
                    | "Object"
                    | "Array"
                    | "Map"
                    | "Set"
                    | "Date"
                    | "RegExp"
                    | "Promise"
            ) && scoping.map_or_else(
                || {
                    !imports.contains_key(name)
                        && index
                            .binding(name, id.span, class, &Arguments::new())
                            .is_none()
                },
                |scope| id.is_global_reference(scope),
            ) {
                index.instances.global_bases.insert(class);
            }
        }
        index
    }

    fn constructor_assignments(&mut self, scoping: Option<&Scoping>) {
        let mut entries = Vec::new();
        for (&class, ctors) in &self.constructors {
            for &ctor in ctors {
                for &call in self.calls.get(&ctor).into_iter().flatten() {
                    entries.push((class, ctor, call));
                }
            }
        }
        for (class, ctor, call) in entries {
            let Some(sources) = assigned_to_this(call, scoping) else {
                continue;
            };
            for source in sources {
                // Spreads and opaque sources may install any member.
                if let Some(Expression::ObjectExpression(object)) =
                    source.as_expression().map(Expression::get_inner_expression)
                {
                    for prop in &object.properties {
                        if let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(p) = prop {
                            let key = p
                                .key
                                .static_name()
                                .and_then(|k| k.as_str().map(str::to_owned));
                            self.record_ctor_member(
                                class,
                                key,
                                super::ctor::CtorMember::Expr {
                                    ctor,
                                    expr: &p.value,
                                },
                            );
                        } else {
                            self.instances.assigned.entry(class).or_default().push(None);
                        }
                    }
                } else {
                    self.instances.assigned.entry(class).or_default().push(None);
                }
            }
        }
    }

    pub(super) fn assigned_member(
        &mut self,
        member: &MemberExpression<'_>,
        rhs: &'a Expression<'a>,
    ) {
        let (Some(class), Some(owner)) = (self.class, self.owner) else {
            return;
        };
        if matches!(
            member.object().get_inner_expression(),
            Expression::ThisExpression(_)
        ) && self
            .constructors
            .get(&class)
            .is_some_and(|entries| entries.contains(&owner))
        {
            let name = member
                .static_property_name()
                .and_then(|key| key.as_str().map(str::to_owned));
            if name.is_some() {
                self.handled(rhs);
            }
            self.record_ctor_member(
                class,
                name,
                super::ctor::CtorMember::Expr {
                    ctor: owner,
                    expr: rhs,
                },
            );
        }
    }

    pub(super) fn selectable(
        &self,
        mut class: Span,
        name: Option<&str>,
        args: &mut Arguments,
    ) -> bool {
        for level in 1..32 {
            let Some(definition) = self.instances.classes.get(&class) else {
                // An unresolved parent may be a function constructor.
                return level > 1;
            };
            let matches = |key: &str| key != "constructor" && name.is_none_or(|n| n == key);
            if definition.body.body.iter().any(|element| {
                !element.r#static()
                    && element.property_key().is_some_and(|key| {
                        !key.is_private_identifier()
                            && key
                                .static_name()
                                .is_none_or(|key| key.as_str().is_some_and(matches))
                    })
            }) || self
                .instances
                .assigned
                .get(&class)
                .is_some_and(|keys| keys.iter().any(|key| key.as_deref().is_none_or(matches)))
            {
                return true;
            }
            if definition.heritage.is_none() || self.instances.global_bases.contains(&class) {
                return false;
            }
            let Some(parent) = self.base(class, args, level) else {
                return true;
            };
            class = parent;
        }
        // A cyclic or excessively deep base chain is incomplete too.
        true
    }
}

fn assigned_to_this<'a>(
    call: &'a CallExpression<'a>,
    scoping: Option<&Scoping>,
) -> Option<&'a [Argument<'a>]> {
    let member = call.callee.get_inner_expression().as_member_expression()?;
    let Expression::Identifier(id) = member.object().get_inner_expression() else {
        return None;
    };
    let (target, sources) = call.arguments.split_first()?;
    (id.name == "Object"
        && member.static_property_name()? == "assign"
        && matches!(
            target.as_expression()?.get_inner_expression(),
            Expression::ThisExpression(_)
        )
        && scoping.is_none_or(|scope| id.is_global_reference(scope)))
    .then_some(sources)
}
