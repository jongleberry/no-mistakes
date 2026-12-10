use super::*;
use oxc_ast::ast::ObjectPropertyKind;

#[path = "runner_table_syntax.rs"]
mod syntax;
use syntax::{const_literal, fixed_runner_key, runner_dispatch};

type Members = std::sync::Arc<Vec<ValueExpression>>;

#[derive(Default)]
pub(super) struct RunnerTables {
    arrays: FxHashMap<String, Members>,
    tables: FxHashMap<String, Table>,
    aliases: FxHashMap<String, Vec<String>>,
    lookups: Vec<Lookup>,
    constant_keys: FxHashMap<usize, FxHashMap<String, String>>,
    allowed_reads: FxHashSet<u32>,
    escaped: FxHashSet<String>,
}

struct Lookup {
    offset: u32,
    argument: usize,
    table: String,
    key: Option<String>,
}

struct Table {
    members: Members,
    keys: FxHashMap<String, std::ops::Range<usize>>,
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
        let mut keys = fx_map();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = match &property.key {
                oxc_ast::ast::PropertyKey::StaticStringLiteral(key) => crate::ast::js_literal(key),
                _ => property.key.literal_name()?.into_cow_str()?,
            };
            if key == "__proto__" || keys.contains_key(key.as_ref()) {
                return None;
            }
            let start = members.len();
            if let Expression::Identifier(alias) = property.value.get_inner_expression() {
                members.extend(arrays.get(alias.name.as_str())?.iter().cloned());
                aliases.push(alias.name.to_string());
                reads.push(alias.span.start);
            } else {
                members.extend(self.runner_array(&property.value)?);
            }
            keys.insert(key.into_owned(), start..members.len());
            if members.len() > 32 {
                return None;
            }
        }
        (!members.is_empty()).then_some((
            Table {
                members: members.into(),
                keys,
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
                self.record_runner_constant(declarator);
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
        if lookup.optional || self.callee_binding_scope(table.name.as_str()) != Some(0) {
            return;
        }
        let key = match lookup.expression.get_inner_expression() {
            Expression::Identifier(name) => self
                .callee_binding_scope(name.name.as_str())
                .and_then(|scope| {
                    self.receiver_escapes
                        .runner_tables
                        .constant_keys
                        .get(&scope)
                })
                .and_then(|bindings| bindings.get(name.name.as_str()))
                .cloned(),
            literal => {
                let Some(key) = fixed_runner_key(literal) else {
                    return;
                };
                Some(key)
            }
        };
        let Some((offset, argument)) = runner_dispatch(body, runner.name.as_str()) else {
            return;
        };
        let data = &mut self.receiver_escapes.runner_tables;
        data.allowed_reads.insert(table.span.start);
        data.lookups.push(Lookup {
            offset,
            argument,
            table: table.name.to_string(),
            key,
        });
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
}
