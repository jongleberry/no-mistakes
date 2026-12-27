use super::{Bindings, Runner};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};

impl Bindings<'_, '_> {
    pub(in super::super) fn bun_registration(&self, callee: &Expression<'_>) -> bool {
        let callee = unwrap_ts_wrappers(callee);
        let (target, factory) = match callee {
            Expression::CallExpression(call) => (&call.callee, true),
            other => (other, false),
        };
        let Some((Runner::Bun, chain)) = self.call(target) else {
            return false;
        };
        matches!(
            (chain.as_slice(), factory),
            (
                ["test" | "it"] | ["test" | "it", "only" | "skip" | "concurrent" | "serial"],
                false
            ) | (["test" | "it", "if" | "skipIf" | "todoIf" | "each"], true)
        )
    }

    /// Whether calling `callee` registers a Vitest test or suite. The answer
    /// holds whether the name is a Vitest global.
    pub(in super::super) fn vitest_registration(&self, callee: &Expression<'_>) -> Option<bool> {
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
                let Some(name) = super::super::configs::bound_name(&declaration.id, symbol)? else {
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
}

fn registers(name: &str) -> bool {
    matches!(name, "test" | "it" | "describe" | "suite")
}
