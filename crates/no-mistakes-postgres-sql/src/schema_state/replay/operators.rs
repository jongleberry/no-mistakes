use super::{SchemaProvenance, SchemaState, SqlSchemaFileFacts};
mod overloads;
use overloads::{declaration, operator_owner, OrderedOverloads};
use sqlparser::ast::{DataType, SchemaName, Statement};
use sqlparser::tokenizer::TokenWithSpan;
use std::collections::{BTreeMap, BTreeSet};

impl SqlSchemaFileFacts {
    pub(crate) fn record_operator(
        &mut self,
        statement: &Statement,
        tokens: &[TokenWithSpan],
        order: &[usize],
        procedural: bool,
    ) {
        // Only unconditional DDL with no intervening drops, transactions or
        // procedural execution can date the catalog signature in this file.
        match statement {
            Statement::CreateTable(table) => {
                self.temporary_type_shadow |= overloads::can_add_temporary_type(table);
            }
            Statement::AlterTable(_) | Statement::CreateIndex(_) | Statement::Set(_) => (),
            Statement::CreateSchema {
                schema_name: SchemaName::Simple(_),
                or_replace: false,
                if_not_exists: false,
                with: None,
                options: None,
                default_collate_spec: None,
                clone: None,
            } if !procedural => (),
            Statement::CreateOperator(op) if !procedural => {
                let [_, symbol] = op.name.0.as_slice() else {
                    self.operator_history_unknown = true;
                    return;
                };
                let varchar = |ty: &Option<DataType>| {
                    matches!(
                        ty,
                        Some(DataType::Varchar(None) | DataType::CharacterVarying(None))
                    )
                };
                let Some(owner) = operator_owner(tokens) else {
                    self.operator_history_unknown = true;
                    return;
                };
                // INTEGER and INT are SQL type keywords. An unqualified
                // int4 name, in contrast, can resolve outside pg_catalog.
                let integer = |ty: &Option<DataType>| {
                    matches!(ty, Some(DataType::Integer(None) | DataType::Int(None)))
                };
                let exact = varchar(&op.left_arg) && varchar(&op.right_arg);
                if !exact {
                    self.comparison_overloads
                        .extend(declaration(op, &owner, symbol, order));
                }
                let declarations = if exact {
                    &mut self.varchar_operators
                } else if integer(&op.left_arg) {
                    &mut self.integer_operators
                } else {
                    &mut self.mixed_operators
                };
                declarations.push((order.to_vec(), owner, symbol.to_string()));
            }
            _ => self.operator_history_unknown = true,
        }
    }
}

/// Earlier files have no comparable statement offsets. Retain their
/// signatures by namespace and symbol until ordered replay finishes.
#[derive(Clone, Default)]
pub(super) struct History {
    unknown: bool,
    stable_casts: bool,
    file_index: usize,
    overloads: OrderedOverloads,
    symbols: BTreeMap<String, BTreeSet<String>>,
    integer_pairs: BTreeMap<String, BTreeSet<String>>,
}

// A later DROP CAST can make the final catalog look stock even when
// the comparison had an implicit cast available at creation time.
pub(super) fn replay_context(
    files: &[(&str, &SqlSchemaFileFacts)],
) -> super::columns::ReplayContext {
    let mut ctx = super::columns::ReplayContext::default();
    ctx.operators.stable_casts = files.iter().all(|(_, file)| {
        let facts = file.ddl_facts();
        !facts.operator_history_unknown && facts.unanalyzable_statements.is_empty()
    });
    // A temporary relation can add a row type ahead of unqualified catalog
    // names. Opaque steps can change types, casts or operator availability.
    if ctx.operators.stable_casts
        && files
            .iter()
            .all(|(_, file)| !file.ddl_facts().temporary_type_shadow)
    {
        ctx.operators.overloads = OrderedOverloads::collect(files);
    }
    ctx
}

impl History {
    pub(super) fn record(&mut self, facts: &SqlSchemaFileFacts) {
        self.file_index += 1;
        self.unknown |= facts.operator_history_unknown || !facts.unanalyzable_statements.is_empty();
        for (_, owner, symbol) in &facts.integer_operators {
            self.integer_pairs
                .entry(symbol.clone())
                .or_default()
                .insert(owner.clone());
        }
        for (_, owner, symbol) in facts.mixed_operators.iter().chain(&facts.varchar_operators) {
            self.symbols
                .entry(symbol.clone())
                .or_default()
                .insert(owner.clone());
        }
    }

    pub(super) fn bind(
        &self,
        origin: &mut SchemaProvenance,
        state: &SchemaState,
        facts: &SqlSchemaFileFacts,
        order: &[usize],
        unknown: bool,
    ) {
        let [(created, owner, symbol)] = facts.varchar_operators.as_slice() else {
            return;
        };
        if unknown
            || facts.operator_history_unknown
            || !facts.unanalyzable_statements.is_empty()
            || !state.search_path_explicit
        {
            return;
        }
        let path = state.search_path.as_slice();
        if !matches!(path, [catalog, first, ..] if catalog == "pg_catalog" && first == owner) {
            return;
        }
        // Before CREATE, an unchecked suffix could supply another exact match.
        let before = order < created.as_slice();
        // Once the exact varchar pair exists it wins before mixed candidates
        // are considered. Earlier expressions only see preceding declarations.
        let visible = |history: &BTreeMap<String, BTreeSet<String>>,
                       local: &[(Vec<usize>, String, String)]| {
            history
                .get(symbol)
                .is_some_and(|owners| path.iter().any(|schema| owners.contains(schema)))
                || local.iter().any(|(at, schema, op)| {
                    at.as_slice() < order && op == symbol && path.contains(schema)
                })
        };
        if before
            && (self.unknown || path.len() != 2 || visible(&self.symbols, &facts.mixed_operators))
        {
            return;
        }
        let requires_integer_cast_check =
            before && visible(&self.integer_pairs, &facts.integer_operators);
        if requires_integer_cast_check && !self.stable_casts {
            return;
        }
        origin.varchar_binding = Some(Box::new(crate::schema_state::model::VarcharBinding {
            owner: owner.clone(),
            symbol: symbol.clone(),
            before_create: before,
            requires_integer_cast_check,
            stable_casts: self.stable_casts,
            later_overloads: if before {
                self.overloads.later(self.file_index, order, owner, symbol)
            } else {
                Vec::new()
            },
        }));
    }
}
