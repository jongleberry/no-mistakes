#[cfg(any(test, debug_assertions, feature = "test-instrumentation"))]
#[path = "allow_paths_test_hook.rs"]
pub mod allow_paths_test_hook;

use super::include_test_files::{deserialize_include_tests, serialize_include_tests};
use super::job_state::{
    deserialize_job_state_as_record, serialize_job_state_as_record, JobStateAsRecordConfig,
};
use super::parse::{deserialize_factories, serialize_factories};
use super::retention::{
    deserialize_unbounded_retention, serialize_unbounded_retention, UnboundedJobRetentionConfig,
};
use super::{QueueFactoryRoles, QueueIncludeTestsConfig};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn normalize_allow_path(pattern: &str) -> &str {
    pattern.trim_start_matches("./")
}

pub(super) fn allow_paths_globset(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    #[cfg(any(test, debug_assertions, feature = "test-instrumentation"))]
    allow_paths_test_hook::note_build();
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        if let Ok(glob) = GlobBuilder::new(normalize_allow_path(pattern))
            .literal_separator(false)
            .build()
        {
            builder.add(glob);
        }
    }
    builder.build().ok()
}

pub(super) fn validate_allow_paths(key: &str, patterns: &[String]) -> Result<(), String> {
    for pattern in patterns {
        if normalize_allow_path(pattern).trim().is_empty() {
            return Err(format!(
                "invalid {key} glob `{pattern}`: expected a non-empty path"
            ));
        }
    }
    validate_globs(key, patterns)
}

pub(super) fn validate_globs(key: &str, patterns: &[String]) -> Result<(), String> {
    for pattern in patterns {
        GlobBuilder::new(normalize_allow_path(pattern))
            .literal_separator(false)
            .build()
            .map_err(|error| format!("invalid {key} glob `{pattern}`: {error}"))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct QueueConfig {
    /// Producer files. A missing key narrows nothing; `[]` on every list that is
    /// set switches the side off. [`Self::enqueue_globs`] returns empty for both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enqueues: Option<Vec<String>>,
    /// Worker files, with the same missing-versus-`[]` distinction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workers: Option<Vec<String>>,
    pub cluster: Option<String>,
    /// Files whose `addAndWait` / `waitUntilFinished` calls are checked.
    /// Empty means every scanned file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wait_scopes: Vec<String>,
}

impl QueueConfig {
    /// The configured producer globs, empty when the key is missing.
    pub fn enqueue_globs(&self) -> &[String] {
        self.enqueues.as_deref().unwrap_or_default()
    }

    /// The configured worker globs, empty when the key is missing.
    pub fn worker_globs(&self) -> &[String] {
        self.workers.as_deref().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct QueuesTopLevelConfig {
    #[serde(
        default,
        deserialize_with = "deserialize_factories",
        serialize_with = "serialize_factories"
    )]
    pub factories: QueueFactoryRoles,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub single_flight: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_job_options: Vec<String>,
    /// A present key replaces `required_job_options` for that queue, including `[]`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub required_job_options_by_queue: BTreeMap<String, Vec<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_unbounded_retention",
        serialize_with = "serialize_unbounded_retention"
    )]
    pub unbounded_job_retention: Option<UnboundedJobRetentionConfig>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_job_state_as_record",
        serialize_with = "serialize_job_state_as_record"
    )]
    pub job_state_as_record: Option<JobStateAsRecordConfig>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_include_tests",
        serialize_with = "serialize_include_tests"
    )]
    pub include_tests: Option<QueueIncludeTestsConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unanalyzable: Option<crate::file_diagnostics::Unanalyzable>,
}
