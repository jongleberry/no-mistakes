use super::super::Collector;
use super::choices::{Choice, Choices};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

mod binding;
mod constant;
mod key;
mod member;
mod relation;
use key::MAX_CONDITION_DEPTH;
use relation::{compare_keys, is_independent_root, KeyRelation};

pub(super) enum BranchOutcome {
    Forced(bool),
    Both,
    Uncomparable,
}

pub(in super::super) enum ChoicesFeasibility {
    Feasible,
    Impossible,
    Uncomparable,
}

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super) fn choices_feasibility(
        &self,
        choices: &Choices<'ast>,
    ) -> ChoicesFeasibility {
        let mut seen = Choices::default();
        let mut saw_uncomparable = choices.is_uncertain();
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
            return if self.is_supported_runtime_condition(test, 0) {
                BranchOutcome::Both
            } else {
                BranchOutcome::Uncomparable
            };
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
        if saw_uncomparable || !self.is_supported_runtime_condition(test, 0) {
            BranchOutcome::Uncomparable
        } else {
            BranchOutcome::Both
        }
    }

    fn is_supported_runtime_condition(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        if depth > MAX_CONDITION_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        match expr {
            Expression::UnaryExpression(unary) => {
                unary.operator == UnaryOperator::LogicalNot
                    && self.is_supported_runtime_condition(&unary.argument, depth + 1)
            }
            Expression::CallExpression(call) => self
                .boolean_call_arg(call)
                .is_some_and(|arg| self.is_supported_runtime_condition(arg, depth + 1)),
            Expression::BinaryExpression(bin)
                if matches!(
                    bin.operator,
                    BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
                ) =>
            {
                if let Some(lit) = self.literal_key(&bin.right) {
                    self.is_valid_literal_cmp(&bin.left, &lit, depth + 1)
                        && self.is_supported_runtime_condition(&bin.left, depth + 1)
                } else if let Some(lit) = self.literal_key(&bin.left) {
                    self.is_valid_literal_cmp(&bin.right, &lit, depth + 1)
                        && self.is_supported_runtime_condition(&bin.right, depth + 1)
                } else {
                    self.is_env_vs_other_runtime(&bin.left, &bin.right, depth + 1)
                }
            }
            Expression::Identifier(ident) => {
                let Some(symbol) = self.bindings.symbol(ident) else {
                    return !matches!(ident.name.as_str(), "undefined" | "NaN" | "Infinity");
                };
                if !self.is_immutable_symbol(symbol) {
                    return false;
                }
                if let Some(init) = self.bindings.constant_initializer(ident) {
                    return self.is_supported_runtime_condition(init, depth + 1);
                }
                if let Some((init, prop)) = self.destructured_member(ident) {
                    return self
                        .resolve_member_root(init, vec![prop], depth + 1)
                        .is_some_and(|key| is_independent_root(&key));
                }
                self.is_unknown_runtime_binding(symbol)
            }
            _ => self
                .comparable_member(expr, depth)
                .is_some_and(|key| is_independent_root(&key)),
        }
    }

    fn is_env_vs_other_runtime(
        &self,
        left: &'ast Expression<'ast>,
        right: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        let is_env = |expr| {
            self.comparable_member(expr, depth)
                .is_some_and(|key| is_independent_root(&key))
        };
        if is_env(left) {
            !is_env(right)
                && (self.is_supported_runtime_condition(right, depth + 1)
                    || self.is_string_literal_iter_binding(right))
        } else if is_env(right) {
            self.is_supported_runtime_condition(left, depth + 1)
                || self.is_string_literal_iter_binding(left)
        } else {
            false
        }
    }

    fn is_immutable_symbol(&self, symbol: SymbolId) -> bool {
        self.read_constants.cached_immutable(symbol, || {
            let scope = self.bindings.semantic.scoping();
            !scope.get_resolved_references(symbol).any(|r| r.is_write())
        })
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
