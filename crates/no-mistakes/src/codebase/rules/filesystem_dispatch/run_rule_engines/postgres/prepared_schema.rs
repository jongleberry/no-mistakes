use super::rules::{
    postgres_array_columns, postgres_bounded_statements, postgres_column_naming,
    postgres_constraint_validate, postgres_explicit_columns, postgres_finite_text_columns,
    postgres_fk_index, postgres_identifier_length, postgres_key_column_types,
    postgres_no_add_column, postgres_object_naming, postgres_redundant_index,
    postgres_require_fk_on_delete, postgres_require_named_constraints,
    postgres_required_predicates, postgres_sql_statement_policy,
    postgres_status_with_lifecycle_timestamps, postgres_table_shape,
};
use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore};

// Both entry points use the caller's source snapshot. Prepared runs also reuse its facts.
macro_rules! file_checker {
    ($name:ident, $rule:ident) => {
        pub(super) fn $name(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
            sources: &Arc<SourceStore>,
            facts: Option<&CheckFactMap>,
        ) -> Result<Vec<RuleFinding>> {
            match facts {
                Some(facts) => {
                    $rule::check_with_files_sources_and_facts(root, config, files, sources, facts)
                }
                None => $rule::check_with_files_and_sources(root, config, files, sources),
            }
        }
    };
}
pub(super) use file_checker;

file_checker!(constraint_validate, postgres_constraint_validate);
file_checker!(no_add_column, postgres_no_add_column);
file_checker!(fk_index, postgres_fk_index);
file_checker!(redundant_index, postgres_redundant_index);
file_checker!(identifier_length, postgres_identifier_length);
file_checker!(key_column_types, postgres_key_column_types);
file_checker!(require_fk_on_delete, postgres_require_fk_on_delete);
file_checker!(
    require_named_constraints,
    postgres_require_named_constraints
);
file_checker!(sql_statement_policy, postgres_sql_statement_policy);

file_checker!(bounded_statements, postgres_bounded_statements);
file_checker!(explicit_columns, postgres_explicit_columns);
file_checker!(required_predicates, postgres_required_predicates);
file_checker!(array_columns, postgres_array_columns);
file_checker!(column_naming, postgres_column_naming);
file_checker!(finite_text, postgres_finite_text_columns);
file_checker!(status_lifecycle, postgres_status_with_lifecycle_timestamps);
file_checker!(table_shape, postgres_table_shape);
file_checker!(object_naming, postgres_object_naming);
