use crate::facts::{
    DynamoBatchUnprocessedState as Batch, DynamoOpKind as Kind, DynamoOperationFact,
    DynamoRetryState as Retry,
};

pub(crate) fn field(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::BatchGetItem => Some("UnprocessedKeys"),
        Kind::BatchWriteItem => Some("UnprocessedItems"),
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) enum Path {
    #[default]
    Discard,
    Return,
    Checked,
    Full,
    Subset {
        bounded: bool,
        delay: bool,
    },
    Uncertain,
}

impl Path {
    pub(crate) fn apply(self, op: &mut DynamoOperationFact) {
        (op.unprocessed, op.retry) = match self {
            Self::Discard => (Batch::Discarded, Retry::None),
            Self::Checked => (Batch::HandledOnlyUnprocessed, Retry::None),
            Self::Return => (Batch::ReturnedToCaller, Retry::None),
            Self::Full => (Batch::RetriedFullBatch, Retry::RetryingFullBatch),
            Self::Uncertain => (Batch::Unknown, Retry::Unknown),
            Self::Subset { bounded, delay } => (
                Batch::HandledOnlyUnprocessed,
                if !bounded {
                    Retry::Unknown
                } else if delay {
                    Retry::BoundedWithBackoff
                } else {
                    Retry::BoundedImmediate
                },
            ),
        };
    }
}
