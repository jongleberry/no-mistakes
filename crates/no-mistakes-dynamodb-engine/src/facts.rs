mod kinds;

pub use kinds::{
    DynamoBatchUnprocessedState, DynamoLanguage, DynamoOpKind, DynamoPaginationState,
    DynamoRetryState, StaticValue,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One target item inside `TransactWriteItems` or `TransactGetItems`.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoTransactionTarget {
    pub table: StaticValue<String>,
    pub key_fingerprint: StaticValue<String>,
    pub line: usize,
    #[serde(skip)]
    pub attributes: BTreeMap<String, String>,
    #[serde(skip)]
    pub is_item: bool,
}

impl DynamoTransactionTarget {
    pub(crate) fn same_key_as(&self, other: &Self) -> bool {
        self.table.known().is_some()
            && self.table == other.table
            && ((!self.is_item
                && !other.is_item
                && self.key_fingerprint.known().is_some()
                && self.key_fingerprint == other.key_fingerprint)
                || (!self.attributes.is_empty() && self.attributes == other.attributes))
    }
}

/// Normalized static fact for one DynamoDB SDK operation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoOperationFact {
    pub language: DynamoLanguage,
    pub file: String,
    pub line: usize,
    pub operation: DynamoOpKind,
    pub table: StaticValue<String>,
    #[serde(skip)]
    pub possible_tables: BTreeSet<String>,
    pub index_name: StaticValue<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub index_name_specified: bool,
    #[serde(skip)]
    pub index_name_uncertain: bool,
    pub consistent_read: StaticValue<bool>,
    #[serde(skip)]
    pub consistent_read_uncertain: bool,
    pub key_condition_expression: StaticValue<String>,
    pub filter_expression: StaticValue<String>,
    #[serde(skip)]
    pub filter_expression_present: bool,
    pub expression_attribute_names: BTreeMap<String, String>,
    #[serde(skip)]
    pub expression_attribute_names_uncertain: bool,
    pub limit: StaticValue<u64>,
    pub batch_size: StaticValue<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_min_size: Option<usize>,
    pub transaction_targets: Vec<DynamoTransactionTarget>,
    #[serde(skip)]
    pub transaction_target_branches: Vec<Vec<DynamoTransactionTarget>>,
    #[serde(skip)]
    pub transaction_branches_truncated: bool,
    pub written_attributes: StaticValue<BTreeSet<String>>,
    pub written_string_attributes: BTreeMap<String, String>,
    /// Literals that only some of the joined paths write, by attribute.
    #[serde(skip)]
    pub path_string_attributes: BTreeMap<String, BTreeSet<String>>,
    pub partition_key_literal: Option<String>,
    pub in_loop: bool,
    #[serde(skip)]
    pub loop_iteration_uncertain: bool,
    pub post_read_filter: bool,
    pub pagination: DynamoPaginationState,
    #[serde(skip)]
    pub ambiguous_pagination_response: bool,
    pub unprocessed: DynamoBatchUnprocessedState,
    #[serde(skip)]
    pub unproven_counted_retry: bool,
    #[serde(skip)]
    pub unproven_delay: bool,
    // Exhaustion is independent of which entries reached each retry.
    #[serde(skip)]
    pub retry_exhaustion: Option<DynamoBatchUnprocessedState>,
    pub retry: DynamoRetryState,
    pub via_wrapper: Option<String>,
    /// A call to a same-file function whose own DynamoDB call was recorded,
    /// and so judged, where it is written.
    #[serde(skip)]
    pub judged_at_definition: bool,
    pub unresolved_builder: bool,
}

impl DynamoOperationFact {
    pub fn new(
        language: DynamoLanguage,
        file: String,
        line: usize,
        operation: DynamoOpKind,
    ) -> Self {
        Self {
            language,
            file,
            line,
            operation,
            ..Self::default()
        }
    }

    /// Every literal that the attribute can have when the operation is sent.
    pub(crate) fn string_values(&self, attribute: &str) -> impl Iterator<Item = &String> {
        let on_some_paths = self.path_string_attributes.get(attribute);
        self.written_string_attributes
            .get(attribute)
            .into_iter()
            .chain(on_some_paths.into_iter().flatten())
    }
}

/// Extracted DynamoDB facts for a single source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoFileFacts {
    pub file: String,
    pub language: DynamoLanguage,
    pub operations: Vec<DynamoOperationFact>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unresolved_send_lines: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
}

impl DynamoFileFacts {
    pub fn has_evidence(&self) -> bool {
        !self.operations.is_empty()
            || !self.unresolved_send_lines.is_empty()
            || self.parse_error.is_some()
    }
}
