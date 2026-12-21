use crate::EmbeddedSqlOptions;
use std::{path::Path, sync::Arc};
mod assignment_type;
pub mod csharp_sql;
pub mod fragments;
mod literal_sql;
pub mod python_sql;
pub mod rust_sql;
pub mod sql;
pub mod swift_sql;

pub fn supports_non_ts_sql(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    rust_sql::supports(path, profile)
        || python_sql::supports(path, profile)
        || csharp_sql::supports(path, profile)
        || swift_sql::supports(path, profile)
}

#[derive(Clone, Debug)]
pub struct PreparationError {
    pub message: Arc<str>,
    pub source_kind: Option<std::io::ErrorKind>,
}
pub type Entry<T> = Result<Arc<T>, Arc<PreparationError>>;
