use super::{SchemaProvenance, SchemaState, SqlSchemaFileFacts};
use crate::idents::ident_key;
use sqlparser::ast::{DataType, SchemaName, Statement};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::{BTreeMap, BTreeSet};

// sqlparser formats operator name parts as SQL, which can collapse adjacent
// quotes. Use the decoded owner from the same statement before formatting.
fn operator_owner(tokens: &[TokenWithSpan]) -> Option<String> {
    let mut code = tokens
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_)));
    for keyword in [Keyword::CREATE, Keyword::OPERATOR] {
        code.next()
            .filter(|t| matches!(&t.token, Token::Word(w) if w.keyword == keyword))?;
    }
    let owner = code.next()?;
    let Token::Word(word) = &owner.token else {
        return None;
    };
    (code.next()?.token == Token::Period).then(|| ident_key(&word.clone().into_ident(owner.span)))
}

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
            Statement::CreateTable(_)
            | Statement::AlterTable(_)
            | Statement::CreateIndex(_)
            | Statement::Set(_) => (),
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
                let declarations = if varchar(&op.left_arg) && varchar(&op.right_arg) {
                    &mut self.varchar_operators
                } else if integer(&op.left_arg) && integer(&op.right_arg) {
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
    ctx
}

impl History {
    pub(super) fn record(&mut self, facts: &SqlSchemaFileFacts) {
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
        }));
    }
}
