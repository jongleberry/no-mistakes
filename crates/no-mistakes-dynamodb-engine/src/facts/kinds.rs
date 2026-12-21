use serde::Serialize;

/// Source language of an extracted DynamoDB SDK operation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DynamoLanguage {
    #[default]
    Rust,
    TypeScript,
    Go,
    Python,
    CSharp,
    Swift,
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

impl DynamoLanguage {
    pub fn is_native_sdk(self) -> bool {
        matches!(self, Self::Go | Self::CSharp | Self::Swift)
    }
}
