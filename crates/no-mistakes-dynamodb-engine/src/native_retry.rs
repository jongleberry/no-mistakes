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
        exhaustion: Option<Batch>,
        bounded: bool,
        delay: bool,
    },
    Uncertain,
    Preserve,
}

impl Path {
    pub(crate) fn apply(self, op: &mut DynamoOperationFact) {
        (op.unprocessed, op.retry) = match self {
            Self::Discard => (Batch::Discarded, Retry::None),
            Self::Checked => (Batch::HandledOnlyUnprocessed, Retry::None),
            Self::Return => (Batch::ReturnedToCaller, Retry::None),
            Self::Full => (Batch::RetriedFullBatch, Retry::RetryingFullBatch),
            Self::Preserve => return,
            Self::Uncertain => (Batch::Unknown, Retry::Unknown),
            Self::Subset {
                bounded,
                delay,
                exhaustion,
            } => {
                op.retry_exhaustion = exhaustion;
                (
                    Batch::HandledOnlyUnprocessed,
                    if !bounded {
                        Retry::Unknown
                    } else if delay {
                        Retry::BoundedWithBackoff
                    } else {
                        Retry::BoundedImmediate
                    },
                )
            }
        };
    }
}

pub(crate) fn subset(bounded: bool, delay: bool, exhaustion: impl FnOnce() -> Path) -> Path {
    let exhaustion = if bounded {
        match exhaustion() {
            Path::Return | Path::Checked | Path::Preserve => None,
            Path::Discard => Some(Batch::Discarded),
            _ => Some(Batch::Unknown),
        }
    } else {
        None
    };
    Path::Subset {
        bounded,
        delay,
        exhaustion,
    }
}

// Some(false) is nonnegative and may be zero, None has no sign proof.
pub(crate) fn combine(left: Option<bool>, right: Option<bool>, product: bool) -> Option<bool> {
    let (a, b) = (left?, right?);
    Some(if product { a && b } else { a || b })
}
