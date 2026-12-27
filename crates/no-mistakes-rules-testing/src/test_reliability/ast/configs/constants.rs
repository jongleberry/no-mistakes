use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};

mod cache;
mod fn_cache;
mod types;
pub(in super::super) use cache::ReadConstants;
pub(super) use fn_cache::NamedFnBoundary;
pub(super) use types::{ConstWrites, NestedArrays, PrimitiveMembers, SymbolWrites};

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
        Some(match self.const_writes(name) {
            ConstWrites::None => configs,
            ConstWrites::Direct {
                invalidated,
                guarded,
            } => configs.changed(name.span, &invalidated, &guarded),
            ConstWrites::OpaqueMutation => Configs::unread_part(Unread::at(name.span)),
        })
    }

    pub(super) fn with_post_writes<R>(&self, f: impl FnOnce() -> R) -> R {
        let prev = self.read_constants.include_post_writes.replace(true);
        let result = f();
        self.read_constants.include_post_writes.set(prev);
        result
    }

    /// Reads `source` once. `circle` stands for it where it is made from itself.
    pub(super) fn once<T>(
        &self,
        source: &'ast T,
        runner: Runner,
        circle: Configs<'ast>,
        read: impl FnOnce() -> Configs<'ast>,
    ) -> Configs<'ast> {
        let known = &self.read_constants.configs;
        let key = (
            std::ptr::from_ref(source).addr(),
            runner == Runner::Vitest,
            self.read_constants.include_post_writes.get(),
        );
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
}
