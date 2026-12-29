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
        if let Some((root, value)) = self.config_member(expression) {
            return if self.is_changed(root) {
                Configs::unread(expression)
            } else {
                // The member still references the object after its initializer runs.
                self.with_post_writes(|| self.configs(value, runner))
            };
        }
        self.read_configs(expression, runner)
    }

    /// Resolve the shape without querying writes. The write scan itself needs
    /// this lookup to distinguish a spread from a possible getter call.
    pub(super) fn config_member(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<(&'ast IdentifierReference<'ast>, &'ast Expression<'ast>)> {
        let member = unwrap_ts_wrappers(expression).as_member_expression()?;
        let Expression::Identifier(root) = unwrap_ts_wrappers(member.object()) else {
            return None;
        };
        let init = self.bindings.constant_initializer(root)?;
        let key = member.static_property_name()?;
        Some((root, self.literal_property(init, key.as_str()?)?))
    }

    pub(super) fn literal_property(
        &self,
        value: &'ast Expression<'ast>,
        key: &str,
    ) -> Option<&'ast Expression<'ast>> {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return None;
        };
        let cache = &self.read_constants.fn_cache;
        if !cache.object_expr_safety(object).plain_literal {
            return None;
        }
        cache.lookup_entry_property(&object.properties, key)?.value
    }

    /// Follow only static properties of a local literal, without re-entering the write scan.
    pub(super) fn literal_member_value(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let mut member = unwrap_ts_wrappers(expression).as_member_expression()?;
        let mut keys = Vec::new();
        loop {
            keys.push(member.static_property_name()?);
            let object = unwrap_ts_wrappers(member.object());
            if let Expression::Identifier(root) = object {
                let mut value = self.bindings.constant_initializer(root)?;
                for key in keys.into_iter().rev() {
                    value = self.literal_property(value, key.as_str()?)?;
                }
                return Some(unwrap_ts_wrappers(value));
            }
            member = object.as_member_expression()?;
        }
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

    pub(in super::super) fn with_post_writes<R>(&self, f: impl FnOnce() -> R) -> R {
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
    pub(in super::super) fn resolve_const(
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
