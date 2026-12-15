use super::{
    evaluate::{File, Value},
    FailedSqlSources,
};
use crate::{fx::FxHashMap, EmbeddedSqlOptions};
use std::sync::Arc;
use std::{collections::BTreeMap, path::PathBuf};
pub mod demand;
pub mod evaluator;
pub mod merge;
pub mod output;
pub mod parallel;
pub mod prepare;
pub(super) mod shared_init;
pub mod work;
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedSql {
    pub text: String,
    pub complete: bool,
    pub only_value_placeholders: bool,
}

pub type ProjectedCalls = BTreeMap<(PathBuf, (u32, u32)), Result<Vec<ProjectedSql>, &'static str>>;

pub struct Profile<'a> {
    pub options: EmbeddedSqlOptions,
    pub files: FxHashMap<PathBuf, File<'a>>,
    pub roots: Vec<PathBuf>,
    pub untrusted_array_intrinsics: bool,
    pub failed_sources: Arc<FailedSqlSources>,
}
