use super::provenance::fk_constraint_line;
use super::{ident_key, qualified_name, SqlSchemaConstraintDef};
use sqlparser::ast::ForeignKeyConstraint;
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract_fk(
    opt_name: Option<String>,
    inline_col: Option<&str>,
    fk: &ForeignKeyConstraint,
    tokens: &[TokenWithSpan],
    validated: bool,
    line: usize,
) -> Option<SqlSchemaConstraintDef> {
    let referenced_table = qualified_name(&fk.foreign_table)?;
    let columns = if fk.columns.is_empty() {
        inline_col.map(|c| vec![c.to_string()]).unwrap_or_default()
    } else {
        fk.columns.iter().map(ident_key).collect()
    };
    let fk_line = fk_constraint_line(tokens, fk, inline_col.is_some(), line);
    Some(SqlSchemaConstraintDef::ForeignKey {
        name: opt_name.or_else(|| fk.name.as_ref().map(ident_key)),
        columns,
        referenced_table,
        referenced_columns: fk.referred_columns.iter().map(ident_key).collect(),
        match_kind: fk
            .match_kind
            .unwrap_or(sqlparser::ast::ConstraintReferenceMatchKind::Simple),
        on_delete: fk.on_delete.as_ref().map_or_else(
            || "no action".to_string(),
            |a| a.to_string().to_ascii_lowercase(),
        ),
        on_update: fk.on_update.as_ref().map_or_else(
            || "no action".to_string(),
            |a| a.to_string().to_ascii_lowercase(),
        ),
        validated: validated
            && fk
                .characteristics
                .as_ref()
                .is_none_or(|c| c.enforced != Some(false)),
        deferrable: super::is_deferrable(fk.characteristics.as_ref()),
        initially_deferred: fk.characteristics.as_ref().is_some_and(|options| {
            options.initially == Some(sqlparser::ast::DeferrableInitial::Deferred)
        }),
        line: fk_line,
    })
}
