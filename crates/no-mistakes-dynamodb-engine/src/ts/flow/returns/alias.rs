//! Locals whose value was computed from a continuation key.

use super::super::super::literals::unwrap_ast;
use super::super::response::mask;
use crate::flow_index::{Binding, DerivedCursor, FlowIndex};
use oxc_ast::ast::{
    BindingIdentifier, Expression, MemberExpression, VariableDeclaration, VariableDeclarationKind,
};

impl FlowIndex {
    pub(in crate::ts::flow) fn remember_constants(&mut self, decl: &VariableDeclaration<'_>) {
        if decl.kind != VariableDeclarationKind::Const {
            return;
        }
        for var in &decl.declarations {
            for id in var.id.get_binding_identifiers() {
                if matches!(self.binding(id.name.as_str()), Some(Binding::Token(_))) {
                    self.returnable_cursor_aliases.insert(id.span.start, None);
                }
            }
            let (Some(id), Some(value)) = (var.id.get_binding_identifier(), &var.init) else {
                continue;
            };
            self.remember_carried_key(id, value);
            let binding = match unwrap_ast(value) {
                Expression::StringLiteral(key) => {
                    Binding::PropertyKey(mask(key.value.as_str().unwrap_or_default()))
                }
                Expression::NumericLiteral(_) => Binding::NumericConstant,
                _ => continue,
            };
            self.bind_value(id.name.to_string(), Some(binding));
        }
    }

    /// Keep a `const` whose value carries one response's intact key: returning
    /// it later returns the key, even if the response has changed since.
    fn remember_carried_key(&mut self, id: &BindingIdentifier<'_>, value: &Expression<'_>) {
        let position = id.span.start;
        if self.returnable_cursor_aliases.contains_key(&position) {
            return;
        }
        let keys = self.carried(value);
        let Some(call) = keys.first().map(|key| key.call) else {
            return;
        };
        if keys
            .iter()
            .any(|key| key.call != call || key.possibly_stripped)
        {
            return;
        }
        let whole = keys.iter().any(|key| key.whole);
        self.returnable_cursor_aliases
            .insert(position, Some(DerivedCursor { call, whole }));
        // A copy of the key, or of a `const` built from it, can also resume a loop.
        if whole && self.key_call(self.cursor_return_value(value)).is_some() {
            let cursor = self.ts_response_field(call, "LastEvaluatedKey");
            self.bind_value(id.name.to_string(), cursor);
        }
    }

    /// A write into a local may drop the key that the local carried.
    pub(in crate::ts::flow) fn forget_carried_alias(&mut self, member: &MemberExpression<'_>) {
        let mut object = unwrap_ast(member.object());
        while let Some(member) = object.as_member_expression() {
            object = unwrap_ast(member.object());
        }
        let Expression::Identifier(id) = object else {
            return;
        };
        let Some(position) = self.timers.declaration(id) else {
            return;
        };
        if let Some(Some(_)) = self.returnable_cursor_aliases.get(&position) {
            self.returnable_cursor_aliases.remove(&position);
        }
    }
}
