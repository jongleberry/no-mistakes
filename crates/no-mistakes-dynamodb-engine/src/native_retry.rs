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
    Subset(Retry, Option<Batch>),
    Delay,
    Uncertain,
    Preserve,
}

// A use we cannot classify ends the proof, including the creation of an alias.
// An unrelated statement only ends it if it leaves the function.
pub(crate) fn after(mentions: bool, exits: bool) -> Option<Path> {
    if mentions {
        Some(Path::Preserve)
    } else {
        exits.then_some(Path::Discard)
    }
}

// One losing branch suffices. Otherwise keep scanning if either arm falls through.
pub(crate) fn branches(a: Option<Path>, b: Option<Path>) -> Option<Path> {
    match (a, b) {
        (Some(Path::Discard), _) | (_, Some(Path::Discard)) => Some(Path::Discard),
        (Some(Path::Preserve), Some(_)) | (Some(_), Some(Path::Preserve)) => Some(Path::Preserve),
        (a, b) => a.and(b),
    }
}

impl Path {
    pub(crate) fn apply(self, op: &mut DynamoOperationFact) {
        (op.unprocessed, op.retry) = match self {
            Self::Discard => (Batch::Discarded, Retry::None),
            Self::Checked => (Batch::HandledOnlyUnprocessed, Retry::None),
            Self::Return => (Batch::ReturnedToCaller, Retry::None),
            Self::Full => (Batch::RetriedFullBatch, Retry::RetryingFullBatch),
            Self::Preserve => return,
            Self::Delay | Self::Uncertain => {
                op.unproven_delay = matches!(self, Self::Delay);
                (Batch::Unknown, Retry::Unknown)
            }
            Self::Subset(retry, exhaustion) => {
                op.retry_exhaustion = exhaustion;
                (Batch::HandledOnlyUnprocessed, retry)
            }
        };
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Delay {
    Immediate,
    Literal,
    Computed,
    Unknown,
}

pub(crate) fn subset(bounded: bool, delay: Delay, path: Path) -> Path {
    use Delay::{Computed, Immediate, Unknown};
    match (delay, path) {
        (_, Path::Delay) | (Unknown, Path::Checked | Path::Return) if bounded => {
            return Path::Delay
        }
        (Unknown, Path::Discard) if bounded => return Path::Discard,
        // For opaque uses keep the pre-existing proof, which accepted only literal waits.
        (Computed, Path::Preserve | Path::Uncertain) | (Unknown, _) => return Path::Uncertain,
        _ => {}
    }
    if !bounded {
        return Path::Subset(Retry::Unknown, None);
    }
    let retry = if delay == Immediate {
        Retry::BoundedImmediate
    } else {
        Retry::BoundedWithBackoff
    };
    Path::Subset(
        retry,
        matches!(path, Path::Discard).then_some(Batch::Discarded),
    )
}

// Some(false) is nonnegative and may be zero, None has no sign proof.
pub(crate) fn combine(left: Option<bool>, right: Option<bool>, product: bool) -> Option<bool> {
    let (a, b) = (left?, right?);
    Some(if product { a && b } else { a || b })
}
