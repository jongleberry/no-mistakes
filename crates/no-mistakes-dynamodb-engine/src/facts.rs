use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Source language of an extracted DynamoDB SDK operation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DynamoLanguage {
    #[default]
    Rust,
    TypeScript,
}

/// Normalized AWS SDK DynamoDB operation kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamoOpKind {
    Scan,
    Query,
    GetItem,
    PutItem,
    UpdateItem,
    DeleteItem,
    BatchGetItem,
    BatchWriteItem,
    TransactWriteItems,
    TransactGetItems,
    PaginateQuery,
    PaginateScan,
    #[default]
    Unknown,
}

impl DynamoOpKind {
    /// Whether this operation writes or modifies an item.
    pub fn is_write(self) -> bool {
        matches!(
            self,
            Self::PutItem
                | Self::UpdateItem
                | Self::DeleteItem
                | Self::BatchWriteItem
                | Self::TransactWriteItems
        )
    }

    /// Whether this operation is a read query/lookup/scan.
    pub fn is_read(self) -> bool {
        matches!(
            self,
            Self::Scan
                | Self::Query
                | Self::GetItem
                | Self::BatchGetItem
                | Self::TransactGetItems
                | Self::PaginateQuery
                | Self::PaginateScan
        )
    }

    /// Whether this operation targets a single item or keyed request.
    pub fn is_single_keyed(self) -> bool {
        matches!(
            self,
            Self::GetItem | Self::PutItem | Self::UpdateItem | Self::DeleteItem
        )
    }
}

/// Statically resolved value or unknown when dynamic.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Default)]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum StaticValue<T> {
    Known(T),
    #[default]
    Unknown,
}

impl<T> StaticValue<T> {
    pub fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown => None,
        }
    }
}

/// How pagination / continuation tokens are handled for a Query or Scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamoPaginationState {
    #[default]
    NotApplicable,
    BoundedLoop,
    UnboundedPaginator,
    SinglePageExplicit,
    ContinuationTokenHandled,
    ContinuationTokenDropped,
    Unknown,
}

/// Retry loop classification around an SDK call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamoRetryState {
    #[default]
    None,
    BoundedWithBackoff,
    BoundedImmediate,
    UnboundedLoop,
    RetryingFullBatch,
    Unknown,
}

/// Handling of `UnprocessedKeys` or `UnprocessedItems` in batch calls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamoBatchUnprocessedState {
    #[default]
    NotApplicable,
    HandledOnlyUnprocessed,
    ReturnedToCaller,
    Discarded,
    RetriedFullBatch,
    Unknown,
}

/// One target item inside `TransactWriteItems` or `TransactGetItems`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoTransactionTarget {
    pub table: StaticValue<String>,
    pub key_fingerprint: StaticValue<String>,
    pub line: usize,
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
    pub consistent_read: StaticValue<bool>,
    pub key_condition_expression: StaticValue<String>,
    pub filter_expression: StaticValue<String>,
    pub expression_attribute_names: BTreeMap<String, String>,
    pub limit: StaticValue<u64>,
    pub batch_size: StaticValue<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_min_size: Option<usize>,
    pub transaction_targets: Vec<DynamoTransactionTarget>,
    pub written_attributes: StaticValue<BTreeSet<String>>,
    pub written_string_attributes: BTreeMap<String, String>,
    pub partition_key_literal: Option<String>,
    pub in_loop: bool,
    pub post_read_filter: bool,
    pub pagination: DynamoPaginationState,
    pub unprocessed: DynamoBatchUnprocessedState,
    pub retry: DynamoRetryState,
    pub via_wrapper: Option<String>,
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
}

/// Extracted DynamoDB facts for a single source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoFileFacts {
    pub file: String,
    pub language: DynamoLanguage,
    pub operations: Vec<DynamoOperationFact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
}
