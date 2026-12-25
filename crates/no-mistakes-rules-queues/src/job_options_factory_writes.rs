//! What a factory body does to the objects that its queue options come from.
use super::params::Params;
use crate::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, ObjectPropertyKind};

/// A name that the options of the queue are read through.
struct Use {
    name: String,
    /// The object holds `defaultJobOptions`, and is not that member itself.
    holds_options: bool,
    /// A local or module constant, not a parameter.
    constant: bool,
    mutated: bool,
}

struct Write {
    name: String,
    /// `x.member = ...`; `None` when any member can change.
    member: Option<String>,
}

#[derive(Default)]
pub(super) struct Effects {
    uses: Vec<Use>,
    writes: Vec<Write>,
    /// Names passed to a function that may fill them.
    handed_on: Vec<String>,
}

impl Effects {
    /// Whether the values that were read may not be the ones the queue gets.
    pub(super) fn reach_options(&self) -> bool {
        self.uses.iter().any(|used| {
            let mut writes = self
                .writes
                .iter()
                .filter(|write| write.name == used.name)
                .peekable();
            // A write that this body does not show, such as through an alias.
            if used.mutated && writes.peek().is_none() {
                return true;
            }
            writes.any(|write| !used.holds_options || write.can_set_defaults())
                || (used.constant && self.handed_on.contains(&used.name))
        })
    }

    pub(super) fn note_assignment(&mut self, target: &AssignmentTarget<'_>) {
        let (name, member) = match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => (Some(id.name.as_str()), None),
            AssignmentTarget::StaticMemberExpression(member) => (
                root_name(&member.object),
                matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(_)
                )
                .then(|| member.property.name.to_string()),
            ),
            AssignmentTarget::ComputedMemberExpression(member) => (root_name(&member.object), None),
            _ => (None, None),
        };
        if let Some(name) = name {
            self.writes.push(Write {
                name: name.to_string(),
                member,
            });
        }
    }

    pub(super) fn note_call(&mut self, call: &CallExpression<'_>) {
        let args = || call.arguments.iter().filter_map(|arg| arg.as_expression());
        match root_name(&call.callee) {
            Some("Object") if is_assign(call) => {
                if let Some(name) = args().next().and_then(root_name) {
                    self.writes.push(Write {
                        name: name.to_string(),
                        member: None,
                    });
                }
            }
            Some("Object" | "JSON" | "console") => {}
            _ => self
                .handed_on
                .extend(args().filter_map(root_name).map(str::to_string)),
        }
    }

    pub(super) fn note_options(
        &mut self,
        expr: &Expression<'_>,
        params: &Params,
        bindings: &ObjectBindings<'_>,
    ) {
        self.follow(expr, true, params, bindings);
    }

    fn follow(
        &mut self,
        expr: &Expression<'_>,
        holds_options: bool,
        params: &Params,
        bindings: &ObjectBindings<'_>,
    ) {
        let mut next =
            |expr: &Expression<'_>, holds: bool| self.follow(expr, holds, params, bindings);
        match expr.get_inner_expression() {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            next(&spread.argument, holds_options);
                        }
                        ObjectPropertyKind::ObjectProperty(prop)
                            if holds_options
                                && property_key_name(&prop.key).as_deref()
                                    == Some("defaultJobOptions") =>
                        {
                            next(&prop.value, false);
                        }
                        _ => {}
                    }
                }
            }
            Expression::LogicalExpression(logical) => {
                next(&logical.left, holds_options);
                next(&logical.right, holds_options);
            }
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if self.uses.iter().any(|used| used.name == name) {
                    return;
                }
                let held = params.holds_options(name);
                let binding = bindings.lookup(name, id.span.start);
                self.uses.push(Use {
                    name: name.to_string(),
                    holds_options: held.unwrap_or(holds_options),
                    constant: held.is_none(),
                    mutated: held.is_none()
                        && binding.is_some_and(|found| bindings.is_mutated(found.resolve_at)),
                });
                if let Some(init) = binding.filter(|_| held.is_none()).and_then(|b| b.init) {
                    self.follow(init, holds_options, params, bindings);
                }
            }
            // `options.defaultJobOptions`
            other => {
                if let Some(member) = root_name(other).filter(|name| params.has(name)) {
                    self.uses.push(Use {
                        name: member.to_string(),
                        holds_options: true,
                        constant: false,
                        mutated: false,
                    });
                }
            }
        }
    }
}

impl Write {
    fn can_set_defaults(&self) -> bool {
        self.member
            .as_deref()
            .is_none_or(|member| member == "defaultJobOptions")
    }
}

fn is_assign(call: &CallExpression<'_>) -> bool {
    matches!(&call.callee, Expression::StaticMemberExpression(callee)
        if callee.property.name == "assign")
}

fn root_name<'e>(expr: &'e Expression<'_>) -> Option<&'e str> {
    let expr = expr.get_inner_expression();
    if let Expression::Identifier(id) = expr {
        return Some(id.name.as_str());
    }
    let member = match expr {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        other => other.as_member_expression(),
    };
    root_name(member?.object())
}
