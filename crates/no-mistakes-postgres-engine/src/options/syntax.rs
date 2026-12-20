use super::EmbeddedSqlOptions;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutorSyntax {
    pub tagged_templates: bool,
    pub global_executors: Vec<String>,
    pub raw_query_methods: Vec<String>,
    pub transaction_methods: Vec<String>,
}

impl ExecutorSyntax {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl EmbeddedSqlOptions {
    pub fn with_executor_syntax(mut self, syntax: &ExecutorSyntax) -> Self {
        self.executor_syntax = syntax.clone();
        self
    }
}
