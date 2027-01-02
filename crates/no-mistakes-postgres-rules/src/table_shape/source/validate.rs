use super::super::{Options, ShapeOptions, RULE_ID};
use crate::column_naming::canonical_base_type;
use anyhow::{ensure, Result};

pub(in super::super) fn types(list: &Option<Vec<String>>) -> Vec<String> {
    list.iter()
        .flatten()
        .map(|ty| canonical_base_type(ty))
        .collect()
}

pub(in super::super) fn validate(opts: &Options, source: bool) -> Result<()> {
    if source {
        ensure!(
            !opts.sql_include.is_empty()
                && opts.sql_include.iter().all(|item| !item.trim().is_empty()),
            "{RULE_ID} option sqlInclude: source mode requires SQL patterns"
        );
        ensure!(
            opts.schema_catalog_path.is_empty()
                && opts.allow.is_empty()
                && opts.banned_table_patterns.is_empty()
                && !opts.report_unreferenced_objects
                && !opts.report_write_only_columns
                && !opts.report_discriminant_triggers
                && !opts.report_duplicate_count_owners,
            "{RULE_ID} source mode supports shapes and sqlInclude only"
        );
    }
    for shape in &opts.shapes {
        let lists = [&shape.allowed_types, &shape.forbidden_types];
        if !source {
            ensure!(shape.match_primary_key_column.is_none() && lists.iter().all(|v| v.is_none()),
                "{RULE_ID} matchPrimaryKeyColumn, allowedTypes and forbiddenTypes require source mode");
            continue;
        }
        validate_shape(shape)?;
    }
    Ok(())
}

fn validate_shape(shape: &ShapeOptions) -> Result<()> {
    if let Some(name) = &shape.match_primary_key_column {
        ensure!(!name.trim().is_empty() && shape.match_primary_key_default_function.is_some(),
                "{RULE_ID} option matchPrimaryKeyColumn: provide a nonblank name and matchPrimaryKeyDefaultFunction");
    }
    ensure!(
        shape.allowed_types.is_none() || shape.forbidden_types.is_none(),
        "{RULE_ID} choose either allowedTypes or forbiddenTypes"
    );
    for list in [&shape.allowed_types, &shape.forbidden_types]
        .into_iter()
        .flatten()
    {
        ensure!(shape.match_column_pattern.is_some() && !list.is_empty() && list.iter().all(|ty| !ty.trim().is_empty()),
                "{RULE_ID} allowedTypes and forbiddenTypes require matchColumnPattern and nonblank types");
    }
    ensure!(
        shape.required_triggers.is_empty()
            && shape.primary_key_types.is_empty()
            && shape.comment_reason_tokens.is_empty()
            && !shape.match_default_only_range_partition
            && !shape.report_duplicate_column_sets
            && shape
                .required_columns
                .iter()
                .all(|col| col.foreign_key.is_none()
                    && col.on_delete.is_none()
                    && col.references.is_none()
                    && col.nullable.is_none()),
        "{RULE_ID} source mode supports only column names, types and generatedFrom requirements"
    );
    Ok(())
}
