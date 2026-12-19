use super::super::super::{
    postgres_array_columns, postgres_bounded_statements, postgres_column_naming,
    postgres_explicit_columns, postgres_finite_text_columns, postgres_object_naming,
    postgres_required_predicates, postgres_status_with_lifecycle_timestamps, postgres_table_shape,
    Result, RuleFinding,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::prepared_schema::file_checker;

file_checker!(bounded_statements, postgres_bounded_statements);
file_checker!(explicit_columns, postgres_explicit_columns);
file_checker!(required_predicates, postgres_required_predicates);
file_checker!(array_columns, postgres_array_columns);
file_checker!(column_naming, postgres_column_naming);
file_checker!(finite_text, postgres_finite_text_columns);
file_checker!(status_lifecycle, postgres_status_with_lifecycle_timestamps);
file_checker!(table_shape, postgres_table_shape);
file_checker!(object_naming, postgres_object_naming);
