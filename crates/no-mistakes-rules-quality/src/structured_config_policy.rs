use anyhow::Result;
use serde::{Deserialize, Deserializer};
use serde_yaml::Value;

mod ancestor_override_subset;
mod equals_file;
mod key_lists;
mod keys;
mod partial;
mod paths;
mod scan;
mod validate;
mod value_assertions;
mod when;
pub use scan::scan;
use value_assertions::assert_value;

pub const RULE_ID: &str = "structured-config-policy";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub(crate) policies: Vec<Policy>,
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        validate::policies(&self.policies)
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Policy {
    pub(crate) files: Vec<String>,
    pub(crate) required_keys: Vec<String>,
    pub(crate) banned_keys: Vec<String>,
    pub(crate) required_key_paths: Vec<Vec<String>>,
    pub(crate) banned_key_paths: Vec<Vec<String>>,
    pub(crate) value_assertions: Vec<ValueAssertion>,
    pub(crate) when: Vec<PolicyWhen>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PolicyWhen {
    pub(crate) key: String,
    pub(crate) key_path: Vec<String>,
    pub(crate) kind: Option<WhenKind>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum WhenKind {
    Object,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ValueAssertion {
    pub(crate) key: String,
    pub(crate) key_path: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_assertion_kind")]
    pub(crate) kind: Option<AssertionKind>,
    pub(crate) prefix: String,
    pub(crate) glob: String,
    pub(crate) value: Option<Value>,
    pub(crate) required_keys: Vec<String>,
    pub(crate) forbidden_keys: Vec<String>,
    pub(crate) required_values: std::collections::BTreeMap<String, Value>,
    pub(crate) required_key_paths: Vec<Vec<String>>,
    pub(crate) forbidden_key_paths: Vec<Vec<String>>,
    pub(crate) required_value_paths: Vec<RequiredValuePath>,
    pub(crate) message: Option<String>,
    pub(crate) file: String,
    pub(crate) from_key: String,
    pub(crate) from_key_path: Option<Vec<String>>,
    pub(crate) extends_key: String,
    pub(crate) overrides_key: String,
    pub(crate) files_key: String,
    pub(crate) exclude_files_key: String,
    pub(crate) rules_key: String,
    #[serde(rename = "match", default)]
    pub(crate) match_mode: MatchMode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RequiredValuePath {
    pub(crate) key_path: Vec<String>,
    pub(crate) value: Value,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum MatchMode {
    #[default]
    All,
    Any,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AssertionKind {
    Boolean,
    RecordOfBoolean,
    PositiveNumber,
    StringArray,
    StringPrefix,
    StringGlob,
    NotSingleFile,
    Equals,
    EqualsFile,
    ObjectShape,
    AncestorOverrideSubset,
}

impl AssertionKind {
    fn from_str(value: &str) -> Option<Self> {
        match value {
            "boolean" => Some(Self::Boolean),
            "record-of-boolean" => Some(Self::RecordOfBoolean),
            "positive-number" => Some(Self::PositiveNumber),
            "string-array" => Some(Self::StringArray),
            "string-prefix" => Some(Self::StringPrefix),
            "string-glob" => Some(Self::StringGlob),
            "not-single-file" => Some(Self::NotSingleFile),
            "equals" => Some(Self::Equals),
            "equals-file" => Some(Self::EqualsFile),
            "object-shape" => Some(Self::ObjectShape),
            "ancestor-override-subset" => Some(Self::AncestorOverrideSubset),
            _ => None,
        }
    }
}

fn deserialize_assertion_kind<'de, D>(deserializer: D) -> Result<Option<AssertionKind>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(value.as_deref().and_then(AssertionKind::from_str))
}

fn value_at_key<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.')
        .try_fold(value, |current, part| current.get(part))
}

#[cfg(test)]
mod ancestor_override_subset_resource_tests;
#[cfg(test)]
mod fixture_ancestor_override_subset_tests;
#[cfg(test)]
mod fixture_equals_file_tests;
#[cfg(test)]
mod jsonc_tests;
#[cfg(test)]
mod selector_tests;
#[cfg(test)]
mod tests;

fn merge_location_finding(
    root: &std::path::Path,
    path: &std::path::Path,
    error: &no_mistakes_workflow_topology::structured_value::StructuredValueError,
) -> no_mistakes_rule_kernel::finding::RuleFinding {
    let file = no_mistakes_rule_kernel::paths::relative_slash_path(root, path);
    let detail = &error.message;
    no_mistakes_rule_kernel::finding::RuleFinding {
        rule: RULE_ID.to_string(),
        message: format!(
            "{file}: {detail}. Write the merged keys explicitly so the policy can check them."
        ),
        file,
        line: error.line.unwrap_or(1),
        import: None,
        target: Some("unanalyzable".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod fixtures;

#[cfg(test)]
mod assertions_tests;
