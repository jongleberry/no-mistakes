use super::*;
use oxc_ast::ast::ObjectPropertyKind;

#[path = "runner_table_syntax.rs"]
mod syntax;
use syntax::{const_literal, runner_dispatch};

type Members = std::sync::Arc<Vec<ValueExpression>>;

#[derive(Default)]
pub(super) struct RunnerTables {
    arrays: FxHashMap<String, Members>,
    tables: FxHashMap<String, Table>,
    aliases: FxHashMap<String, Vec<String>>,
    lookups: Vec<(u32, usize, String)>,
    allowed_reads: FxHashSet<u32>,
    escaped: FxHashSet<String>,
}

struct Table {
    members: Members,
    aliases: Vec<String>,
}

impl ImportCollector {
    fn record_runner_table(&mut self, declaration: &VariableDeclarator<'_>) {
        if self.current_lexical_scope_id() != 0 {
            return;
        }
        let BindingPattern::BindingIdentifier(binding) = &declaration.id else {
            return;
        };
        let Some(literal) = declaration.init.as_ref().and_then(const_literal) else {
            return;
        };
        let name = binding.name.to_string();
        if let Some(members) = self.runner_array(literal) {
            self.receiver_escapes
                .runner_tables
                .arrays
                .insert(name, members.into());
        } else if let Some((table, reads)) = self.runner_table(literal) {
            let data = &mut self.receiver_escapes.runner_tables;
            for alias in &table.aliases {
                data.aliases
                    .entry(alias.clone())
                    .or_default()
                    .push(name.clone());
            }
            data.tables.insert(name, table);
            data.allowed_reads.extend(reads);
        }
    }

    fn runner_table(&self, literal: &Expression<'_>) -> Option<(Table, Vec<u32>)> {
        let Expression::ObjectExpression(object) = literal else {
            return None;
        };
        let arrays = &self.receiver_escapes.runner_tables.arrays;
        let mut members = Vec::new();
        let mut aliases = Vec::new();
        let mut reads = Vec::new();
        let mut keys = fx_set();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = property.key.literal_name()?;
            if key == "__proto__" || !keys.insert(key) {
                return None;
            }
            if let Expression::Identifier(alias) = property.value.get_inner_expression() {
                members.extend(arrays.get(alias.name.as_str())?.iter().cloned());
                aliases.push(alias.name.to_string());
                reads.push(alias.span.start);
            } else {
                members.extend(self.runner_array(&property.value)?);
            }
            if members.len() > 32 {
                return None;
            }
        }
        (!members.is_empty()).then_some((
            Table {
                members: members.into(),
                aliases,
            },
            reads,
        ))
    }

    pub(in super::super) fn record_runner_declarations(
        &mut self,
        declaration: &VariableDeclaration<'_>,
    ) {
        if self.collect_call_eligibility
            && self.collect_value_flow
            && declaration.kind == VariableDeclarationKind::Const
        {
            for declarator in &declaration.declarations {
                self.record_runner_table(declarator);
            }
        }
    }

    pub(in super::super) fn record_runner_lookup(
        &mut self,
        right: &Expression<'_>,
        body: &Statement<'_>,
        left: &ForStatementLeft<'_>,
    ) {
        if !self.collect_call_eligibility || !self.collect_value_flow {
            return;
        }
        let ForStatementLeft::VariableDeclaration(declaration) = left else {
            return;
        };
        let [binding] = declaration.declarations.as_slice() else {
            return;
        };
        let BindingPattern::BindingIdentifier(runner) = &binding.id else {
            return;
        };
        if declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        let Expression::ComputedMemberExpression(lookup) = right.get_inner_expression() else {
            return;
        };
        let Expression::Identifier(table) = lookup.object.get_inner_expression() else {
            return;
        };
        if lookup.optional
            || !matches!(
                lookup.expression.get_inner_expression(),
                Expression::Identifier(_)
            )
            || self.callee_binding_scope(table.name.as_str()) != Some(0)
        {
            return;
        }
        let Some((offset, argument)) = runner_dispatch(body, runner.name.as_str()) else {
            return;
        };
        let data = &mut self.receiver_escapes.runner_tables;
        data.allowed_reads.insert(table.span.start);
        data.lookups
            .push((offset, argument, table.name.to_string()));
    }

    pub(super) fn record_runner_reference(&mut self, identifier: &IdentifierReference<'_>) {
        if self.collect_call_eligibility
            && self.collect_value_flow
            && !self
                .receiver_escapes
                .runner_tables
                .allowed_reads
                .contains(&identifier.span.start)
            && self.callee_binding_scope(identifier.name.as_str()) == Some(0)
        {
            self.receiver_escapes
                .runner_tables
                .escaped
                .insert(identifier.name.to_string());
        }
    }

    pub(super) fn finish_runner_tables(&mut self) {
        let data = std::mem::take(&mut self.receiver_escapes.runner_tables);
        let exports = self.value_flow.for_of.exported.get(&0);
        let closed = |name: &str| {
            !data.escaped.contains(name) && !exports.is_some_and(|names| names.contains(name))
        };
        let closed_aliases: FxHashSet<_> = data
            .aliases
            .iter()
            .filter_map(|(alias, tables)| {
                (closed(alias) && tables.iter().all(|table| closed(table)))
                    .then_some(alias.as_str())
            })
            .collect();
        for (offset, argument, name) in &data.lookups {
            let Some(table) = data.tables.get(name).filter(|_| closed(name)) else {
                continue;
            };
            if table
                .aliases
                .iter()
                .all(|alias| closed_aliases.contains(alias.as_str()))
            {
                self.value_flow
                    .for_of
                    .runner_dispatches
                    .insert(*offset, (*argument, table.members.clone()));
            }
        }
    }
}
