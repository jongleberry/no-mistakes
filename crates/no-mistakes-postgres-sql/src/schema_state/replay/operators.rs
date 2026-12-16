use super::{SchemaProvenance, SchemaState, SqlSchemaFileFacts};
use sqlparser::ast::{DataType, Statement};

impl SqlSchemaFileFacts {
    pub(crate) fn record_operator(
        &mut self,
        statement: &Statement,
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
            Statement::CreateOperator(op) if !procedural => {
                let [owner, symbol] = op.name.0.as_slice() else {
                    self.operator_history_unknown = true;
                    return;
                };
                let varchar = |ty: &Option<DataType>| {
                    matches!(
                        ty,
                        Some(DataType::Varchar(None) | DataType::CharacterVarying(None))
                    )
                };
                if varchar(&op.left_arg) && varchar(&op.right_arg) {
                    self.varchar_operators.push((
                        order.to_vec(),
                        owner.to_string().to_ascii_lowercase(),
                        symbol.to_string(),
                    ));
                } else {
                    // A mixed signature can beat text equality for an unknown literal.
                    self.operator_history_unknown = true;
                }
            }
            _ => self.operator_history_unknown = true,
        }
    }
}

pub(super) fn bind(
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
    if before && path.len() != 2 {
        return;
    }
    origin.varchar_binding = Some(Box::new(crate::schema_state::model::VarcharBinding {
        owner: owner.clone(),
        symbol: symbol.clone(),
        before_create: before,
    }));
}
