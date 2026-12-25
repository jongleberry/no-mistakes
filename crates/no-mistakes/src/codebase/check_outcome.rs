use no_mistakes_ts_facts::syntax_error::{located, unlocated};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckFailure {
    pub consumer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub property: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug)]
pub enum Prerequisite<T> {
    Ready(T),
    Failed(Vec<CheckFailure>),
}

impl CheckFailure {
    pub fn is_blocking(&self) -> bool {
        self.consumer != "dotnet-test-filter"
    }

    pub fn new(consumer: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            consumer: consumer.into(),
            file: None,
            property: None,
            message: message.into(),
        }
    }

    /// The message for output that does not show `file`. A syntax error starts at
    /// its position, so its file goes in front.
    pub fn located_message(&self) -> String {
        match &self.file {
            Some(file) if unlocated(&self.message) == Some(self.message.as_str()) => {
                located(file.display(), &self.message)
            }
            _ => self.message.clone(),
        }
    }
}

pub use no_mistakes_rule_kernel::input_failure::CheckInputFailure;

#[doc(hidden)]
pub fn check_application_key(rule: &crate::config::v2::schema::RuleDef, ordinal: usize) -> String {
    format!(
        "codebase.application.{}.{}",
        rule.rule,
        rule.resolved_application_index.unwrap_or(ordinal)
    )
}
