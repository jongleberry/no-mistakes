use super::super::Collector;
use super::choices::{Choice, Choices};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;

mod constant;
mod key;
mod member;
mod relation;
use relation::{compare_keys, KeyRelation};

pub(super) enum BranchOutcome {
    Forced(bool),
    Both,
    Uncomparable,
}

pub(super) enum ChoicesFeasibility {
    Feasible,
    Impossible,
    Uncomparable,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn choices_feasibility(&self, choices: &Choices<'ast>) -> ChoicesFeasibility {
        let mut seen = Choices::default();
        let mut saw_uncomparable = false;
        for choice in choices.iter() {
            match self.compare_condition(choice.test, &seen) {
                BranchOutcome::Forced(val) if val != choice.taken => {
                    return ChoicesFeasibility::Impossible;
                }
                BranchOutcome::Uncomparable => saw_uncomparable = true,
                BranchOutcome::Forced(_) | BranchOutcome::Both => {}
            }
            seen.push(*choice);
        }
        if saw_uncomparable {
            ChoicesFeasibility::Uncomparable
        } else {
            ChoicesFeasibility::Feasible
        }
    }

    pub(super) fn compare_condition(
        &self,
        test: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> BranchOutcome {
        if let Some(val) = self.const_bool(test, 0) {
            return BranchOutcome::Forced(val);
        }
        if choices.is_empty() {
            return BranchOutcome::Both;
        }
        let inner = self.comparable_choice(Choice::new(test, true));
        let mut saw_uncomparable = inner.is_none();
        for known in choices.iter() {
            let Some((known_key, known_taken)) = self.comparable_choice(*known) else {
                saw_uncomparable = true;
                continue;
            };
            let Some((inner_key, inner_taken)) = &inner else {
                continue;
            };
            match compare_keys(&known_key, known_taken, inner_key, *inner_taken) {
                KeyRelation::Forced(val) => return BranchOutcome::Forced(val),
                KeyRelation::Uncomparable => saw_uncomparable = true,
                KeyRelation::Independent => {}
            }
        }
        if saw_uncomparable {
            BranchOutcome::Uncomparable
        } else {
            BranchOutcome::Both
        }
    }

    fn is_immutable_symbol(&self, symbol: SymbolId) -> bool {
        let scope = self.bindings.semantic.scoping();
        !scope.get_resolved_references(symbol).any(|r| r.is_write())
    }

    fn immutable_const_init(
        &self,
        ident: &IdentifierReference<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let symbol = self.bindings.symbol(ident)?;
        self.is_immutable_symbol(symbol)
            .then(|| self.bindings.constant_initializer(ident))
            .flatten()
    }

    fn boolean_call_arg(&self, call: &'ast CallExpression<'ast>) -> Option<&'ast Expression<'ast>> {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if callee.name != "Boolean" || self.bindings.symbol(callee).is_some() {
            return None;
        }
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        arg.as_expression()
    }
}
