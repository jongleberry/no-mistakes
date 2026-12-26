use super::super::{bindings::Runner, retry_count, Collector};
use super::choices::Choices;
use super::combinations::Configs;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use rustc_hash::FxHashMap;
use std::cell::RefCell;

/// The configurations of values that were read before, by their address. A
/// constant that names another one twice would double the work at each step.
#[derive(Default)]
pub(in super::super) struct ReadConstants<'ast>(RefCell<FxHashMap<(usize, bool), Configs<'ast>>>);

impl<'ast> Collector<'_, 'ast> {
    /// Every configuration that `expression` can evaluate to.
    pub(in super::super) fn configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        if let Expression::Identifier(name) = unwrap_ts_wrappers(expression) {
            if let Some(configs) = self.constant_configs(name, runner) {
                return configs;
            }
        }
        self.read_configs(expression, runner)
    }

    /// The configurations of a `const`, if `name` stands for one.
    pub(super) fn constant_configs(
        &self,
        name: &IdentifierReference<'ast>,
        runner: Runner,
    ) -> Option<Configs<'ast>> {
        let value = self.bindings.constant_initializer(name)?;
        let configs = self.once(value, runner, Configs::unread(value), || {
            self.configs(value, runner)
        });
        let writes = self.const_writes(name);
        Some(if writes.is_empty() {
            configs
        } else {
            configs.changed(name.span, &writes)
        })
    }

    /// Reads `source` once. `circle` stands for it where it is made from itself.
    pub(super) fn once<T>(
        &self,
        source: &'ast T,
        runner: Runner,
        circle: Configs<'ast>,
        read: impl FnOnce() -> Configs<'ast>,
    ) -> Configs<'ast> {
        let known = &self.read_constants.0;
        let key = (std::ptr::from_ref(source).addr(), runner == Runner::Vitest);
        if let Some(known) = known.borrow().get(&key) {
            return known.clone();
        }
        known.borrow_mut().insert(key, circle);
        let configs = read();
        known.borrow_mut().insert(key, configs.clone());
        configs
    }

    /// The value of a `const`, or `expression` itself.
    pub(super) fn resolve_const(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> &'ast Expression<'ast> {
        let mut value = expression;
        while let Expression::Identifier(name) = unwrap_ts_wrappers(value) {
            // An initializer names only what is declared before it, so this ends.
            let Some(initializer) = self.bindings.constant_initializer(name) else {
                break;
            };
            value = initializer;
        }
        value
    }

    /// Follows local `const`s and applies `choices` until neither narrows `value`.
    fn resolve_under_choices(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> &'ast Expression<'ast> {
        let mut value = unwrap_ts_wrappers(self.resolve_const(value));
        loop {
            let branched = unwrap_ts_wrappers(choices.branch(value));
            if std::ptr::eq(branched, value) {
                return value;
            }
            value = unwrap_ts_wrappers(self.resolve_const(branched));
        }
    }

    /// The highest retry count that `value` can have under `choices`.
    pub(super) fn count(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> Option<u64> {
        match self.resolve_under_choices(value, choices) {
            Expression::ConditionalExpression(choice) => {
                let highest = self.count(&choice.consequent, choices)?;
                Some(highest.max(self.count(&choice.alternate, choices)?))
            }
            value => retry_count(value),
        }
    }

    /// Whether any static branch of `value` (following local `const`s under
    /// `choices`) satisfies `predicate`.
    pub(super) fn matches_static_alternative(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        predicate: &impl Fn(&Expression<'_>) -> bool,
    ) -> bool {
        match self.resolve_under_choices(value, choices) {
            Expression::ConditionalExpression(branch) => {
                self.matches_static_alternative(&branch.consequent, choices, predicate)
                    || self.matches_static_alternative(&branch.alternate, choices, predicate)
            }
            leaf => predicate(leaf),
        }
    }
}
