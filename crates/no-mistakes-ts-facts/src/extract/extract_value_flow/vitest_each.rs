use super::{plain_call, CallableId, ImportCollector};
use crate::extract::ValueProjection;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, IdentifierReference, VariableDeclaration,
    VariableDeclarationKind,
};

#[derive(Default)]
pub struct Tables {
    pub providers: FxHashSet<String>,
    named: FxHashMap<String, Row>,
    reads: FxHashSet<u32>,
    callbacks: FxHashMap<CallableId, Table>,
}

enum Table {
    Inline(Row),
    Named(String),
}

#[path = "vitest_each_rows.rs"]
mod rows;
use rows::{literal, Row};

impl ImportCollector {
    pub(in super::super::super) fn note_each_tables(
        &mut self,
        declaration: &VariableDeclaration<'_>,
    ) {
        if self.vitest_each.providers.is_empty()
            || declaration.kind != VariableDeclarationKind::Const
        {
            return;
        }
        for item in &declaration.declarations {
            if let BindingPattern::BindingIdentifier(id) = &item.id {
                if let Some(shape) = item.init.as_ref().and_then(literal) {
                    self.vitest_each.named.insert(id.name.to_string(), shape);
                }
            }
        }
    }

    // Predeclare candidates so even a closure before the declaration can invalidate one.
    pub(in super::super::super) fn note_each_reference(&mut self, id: &IdentifierReference<'_>) {
        let name = id.name.as_str();
        if self.vitest_each.named.contains_key(name)
            && !self.vitest_each.reads.contains(&id.span.start)
            && self.callee_binding_scope(name) == Some(0)
        {
            self.vitest_each.named.remove(name);
        }
    }

    pub(in super::super) fn note_each_callback(&mut self, call: &CallExpression<'_>) {
        if self.vitest_each.providers.is_empty() {
            return;
        }
        let Some(each) = plain_call(&call.callee) else {
            return;
        };
        let Expression::StaticMemberExpression(member) = each.callee.get_inner_expression() else {
            return;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return;
        };
        if member.property.name != "each"
            || member.optional
            || each.arguments.len() != 1
            || self
                .callee_binding_scope(id.name.as_str())
                .is_some_and(|scope| scope != 0)
            || !self.vitest_each.providers.contains(id.name.as_str())
        {
            return;
        }
        let Some(callback) = call.arguments.get(1).and_then(|arg| arg.as_expression()) else {
            return;
        };
        let owner = match callback.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => CallableId(arrow.span.start),
            Expression::FunctionExpression(function) if function.id.is_none() => {
                CallableId(function.span.start)
            }
            _ => return,
        };
        let Some(arg) = each.arguments[0].as_expression() else {
            return;
        };
        let table = match arg.get_inner_expression() {
            Expression::Identifier(name)
                if self.callee_binding_scope(name.name.as_str()) == Some(0) =>
            {
                self.vitest_each.reads.insert(name.span.start);
                Table::Named(name.name.to_string())
            }
            value => {
                let Some(shape) = literal(value) else { return };
                Table::Inline(shape)
            }
        };
        self.vitest_each.callbacks.insert(owner, table);
    }

    pub(in super::super::super) fn finish_each_callbacks(&mut self) {
        let tables = &self.vitest_each;
        if tables.callbacks.is_empty() {
            return;
        }
        let flow = &mut self.value_flow;
        // Object rows are shared by reference across registrations. A whole-row
        // parameter can write a property read by another callback.
        let mut receivers = FxHashMap::default();
        for param in &flow.parameters {
            if let Some(Table::Named(name)) = tables.callbacks.get(&param.owner) {
                if param.index == 0
                    && param.projection.is_empty()
                    && matches!(tables.named.get(name), Some(Row::Object(_)))
                {
                    receivers.insert((param.scope, &param.name), name);
                }
            }
        }
        let mut changed = FxHashSet::default();
        for write in &flow.identifier_writes {
            if let (Some(name), Some(field)) = (
                receivers.get(&(write.scope, &write.name)),
                write.members.first(),
            ) {
                changed.insert((*name, field.as_ref()));
            }
        }
        let written: FxHashSet<_> = flow
            .identifier_writes
            .iter()
            .map(|write| (write.scope, write.name.as_str()))
            .collect();
        for param in &flow.parameters {
            let shape = match tables.callbacks.get(&param.owner) {
                Some(Table::Inline(row)) => Some(row),
                Some(Table::Named(name))
                    if !flow
                        .for_of
                        .exported
                        .get(&0)
                        .is_some_and(|names| names.contains(name)) =>
                {
                    tables.named.get(name)
                }
                _ => None,
            };
            let closed = match (shape, param.projection.as_slice()) {
                (Some(Row::Positional(width)), []) => param.index < *width,
                (Some(Row::Object(fields)), [ValueProjection::Member(key)]) => {
                    if let Some(Table::Named(name)) = tables.callbacks.get(&param.owner) {
                        if fields.contains(key)
                            && (changed.contains(&(name, Some(key)))
                                || changed.contains(&(name, None)))
                        {
                            flow.identifiers
                                .mutated_each_parameters
                                .entry(param.scope)
                                .or_default()
                                .insert(param.name.clone());
                            continue;
                        }
                    }
                    param.index == 0 && fields.contains(key)
                }
                _ => false,
            };
            if closed
                && !param.has_default
                && param.invalidated_at.is_none()
                && !written.contains(&(param.scope, param.name.as_str()))
            {
                flow.identifiers
                    .each_parameters
                    .entry(param.scope)
                    .or_default()
                    .insert(param.name.clone());
            }
        }
    }
}
