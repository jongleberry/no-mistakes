//! A list selected for a join can stay closed even when the other choice
//! is unknown. Only prove the original list stays intact, never which
//! elements the choice contains.
use super::{Arguments, Passed, Uses};
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, FunctionBody, IdentifierReference, Statement,
};
use oxc_span::Span;

pub(super) struct Choice {
    scope: Span,
    argument: u32,
    passed: Passed,
    escapes: bool,
}

impl Uses {
    /// `const chosen = flag ? names : names.filter(...); return list(chosen, prefix)`.
    /// All other reads of names (including the filter) get their usual checks.
    pub(in super::super) fn note_choice(&mut self, body: &FunctionBody<'_>) {
        let [Statement::VariableDeclaration(decl), Statement::ReturnStatement(ret)] =
            body.statements.as_slice()
        else {
            return;
        };
        let [item] = decl.declarations.as_slice() else {
            return;
        };
        let (
            true,
            BindingPattern::BindingIdentifier(alias),
            Some(Expression::ConditionalExpression(test)),
        ) = (decl.kind.is_const(), &item.id, &item.init)
        else {
            return;
        };
        let Some(Expression::CallExpression(call)) = &ret.argument else {
            return;
        };
        let Expression::Identifier(callee) = &call.callee else {
            return;
        };
        if call.optional
            || call
                .arguments
                .iter()
                .any(|arg| matches!(arg, Argument::SpreadElement(_)))
        {
            return;
        }
        let Some((index, argument)) =
            call.arguments
                .iter()
                .enumerate()
                .find_map(|(index, arg)| match arg {
                    Argument::Identifier(id) if id.name == alias.name => {
                        Some((index, id.span.start))
                    }
                    _ => None,
                })
        else {
            return;
        };
        for arm in [&test.consequent, &test.alternate] {
            let Expression::Identifier(list) = arm else {
                continue;
            };
            if self.strings.contains(list.name.as_str()) && !self.shadows.contains(list) {
                self.safe.insert(list.span.start);
                let passed = Passed {
                    list: list.name.to_string(),
                    at: list.span.start,
                    function: callee.name.to_string(),
                    call: call.span.start,
                    index,
                };
                self.arguments
                    .choices
                    .entry(alias.name.to_string())
                    .or_default()
                    .push(Choice {
                        scope: body.span,
                        argument,
                        passed,
                        escapes: false,
                    });
            }
        }
    }
}

impl Arguments {
    /// Even a capture in the initializer could expose the original array.
    pub(in super::super) fn reference(&mut self, id: &IdentifierReference<'_>) {
        if let Some(choices) = self.choices.get_mut(id.name.as_str()) {
            for choice in choices {
                if choice.scope.contains_inclusive(id.span) && choice.argument != id.span.start {
                    choice.escapes = true;
                }
            }
        }
    }

    pub(super) fn settle_choices(&mut self, unsafe_names: &mut crate::fx::FxHashSet<String>) {
        for choice in self.choices.drain().flat_map(|(_, choices)| choices) {
            if choice.escapes {
                unsafe_names.insert(choice.passed.list);
            } else {
                self.passed.push(choice.passed);
            }
        }
    }
}
