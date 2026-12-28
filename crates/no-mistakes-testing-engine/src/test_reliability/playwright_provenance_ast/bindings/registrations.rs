use super::{Bindings, Runner};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;

pub fn bound_name(pattern: &BindingPattern<'_>, symbol: SymbolId) -> Option<Option<String>> {
    match pattern {
        BindingPattern::BindingIdentifier(_) => Some(None),
        BindingPattern::ObjectPattern(object) => {
            let property = object.properties.iter().find(|property| {
                let bound = property.value.get_binding_identifier();
                bound.is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
            })?;
            Some(Some(property_key_name(&property.key)?.into_owned()))
        }
        _ => None,
    }
}

impl Bindings<'_, '_> {
    /// Whether calling `callee` registers a Vitest test or suite. The answer
    /// holds whether the name is a Vitest global.
    pub fn vitest_registration(&self, callee: &Expression<'_>) -> Option<bool> {
        match unwrap_ts_wrappers(callee) {
            Expression::Identifier(identifier) => self.registering_name(identifier),
            // `test.each(cases)(…)`, `test.extend(fixtures)(…)`
            Expression::CallExpression(call) => self.returned_registration(&call.callee),
            // test.each`…`(…)
            Expression::TaggedTemplateExpression(tagged) => self.returned_registration(&tagged.tag),
            node => {
                let member = node.as_member_expression()?;
                let name = member.static_property_name()?;
                if let Expression::Identifier(object) = unwrap_ts_wrappers(member.object()) {
                    if self.is_vitest_namespace(object) {
                        return registers(name.as_str()?).then_some(false);
                    }
                }
                // `test.only`, `describe.concurrent`
                self.vitest_registration(member.object())
            }
        }
    }

    /// Members that return a function which registers tests.
    fn returned_registration(&self, callee: &Expression<'_>) -> Option<bool> {
        let member = unwrap_ts_wrappers(callee).as_member_expression()?;
        matches!(
            member.static_property_name()?.as_str()?,
            "each" | "for" | "skipIf" | "runIf" | "extend"
        )
        .then(|| self.vitest_registration(member.object()))
        .flatten()
    }

    fn registering_name(&self, identifier: &IdentifierReference<'_>) -> Option<bool> {
        let Some(symbol) = self.symbol(identifier) else {
            return (self.vitest_globals && registers(identifier.name.as_str())).then_some(true);
        };
        match self.imports.get(&symbol) {
            Some((Runner::Vitest, Some(name))) => registers(name).then_some(false),
            Some(_) => None,
            None => {
                let declaration = self.constant_declaration(identifier)?;
                let initializer = declaration.init.as_ref()?;
                let Some(name) = bound_name(&declaration.id, symbol)? else {
                    return self.vitest_registration(initializer);
                };
                // A destructured property belongs to the runner only on its namespace.
                let Expression::Identifier(namespace) = unwrap_ts_wrappers(initializer) else {
                    return None;
                };
                (registers(&name) && self.is_vitest_namespace(namespace)).then_some(false)
            }
        }
    }

    fn is_vitest_namespace(&self, identifier: &IdentifierReference<'_>) -> bool {
        self.symbol(identifier)
            .is_some_and(|symbol| matches!(self.imports.get(&symbol), Some((Runner::Vitest, None))))
    }

    /// For Bun registrations, return whether the test can inherit defaults. Calls that only create a
    /// conditional registration, such as the inner `test.if(condition)` call,
    /// are not themselves registrations.
    pub(in super::super) fn bun_registration(&self, callee: &Expression<'_>) -> Option<bool> {
        let mut chain = Vec::new();
        let mut node = unwrap_ts_wrappers(callee);
        let mut returned = false;
        let mut skipped = false;
        loop {
            if let Some(member) = node.as_member_expression() {
                chain.push(member.static_property_name()?.as_str()?);
                node = unwrap_ts_wrappers(member.object());
                continue;
            }
            match node {
                Expression::CallExpression(call) => {
                    returned = true;
                    node = unwrap_ts_wrappers(&call.callee);
                    skipped |= skips_test(call);
                }
                Expression::TaggedTemplateExpression(tagged) => {
                    returned = true;
                    node = unwrap_ts_wrappers(&tagged.tag);
                }
                _ => break,
            }
        }
        let Expression::Identifier(identifier) = node else {
            return None;
        };
        let symbol = self.symbol(identifier)?;
        let (Runner::Bun, name) = self.imports.get(&symbol)? else {
            return None;
        };
        if let Some(name) = name.as_deref() {
            chain.push(name);
        }
        chain.reverse();
        let ["test" | "it", modifiers @ ..] = chain.as_slice() else {
            return None;
        };
        let registration = modifiers.iter().all(|name| {
            matches!(
                *name,
                "skip"
                    | "each"
                    | "if"
                    | "skipIf"
                    | "todoIf"
                    | "serial"
                    | "concurrent"
                    | "only"
                    | "failing"
            )
        });
        let waiting = matches!(
            modifiers.last().copied(),
            Some("each" | "if" | "skipIf" | "todoIf")
        );
        (registration && (returned || !waiting)).then_some(!skipped && !modifiers.contains(&"skip"))
    }
}

fn skips_test(call: &CallExpression<'_>) -> bool {
    let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() else {
        return false;
    };
    let condition = call.arguments.first().and_then(|arg| arg.as_expression());
    let Some(Expression::BooleanLiteral(flag)) = condition.map(unwrap_ts_wrappers) else {
        return false;
    };
    matches!(
        (
            member.static_property_name().and_then(|name| name.as_str()),
            flag.value
        ),
        (Some("if"), false) | (Some("skipIf" | "todoIf"), true)
    )
}

fn registers(name: &str) -> bool {
    matches!(name, "test" | "it" | "describe" | "suite")
}
