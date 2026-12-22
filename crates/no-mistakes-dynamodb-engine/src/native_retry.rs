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

#[derive(Clone, Copy)]
pub(crate) enum Path {
    Discard,
    Return,
    Checked,
    Full,
    Subset(Retry, Option<Batch>),
    Delay,
    Uncertain,
    Preserve,
}

#[derive(Clone, Copy)]
pub(crate) enum Exit {
    Next(Path),
    Success,
    Failure,
}

// Only a successful exit can lose work. An opaque use ends the proof.
pub(crate) fn after(mentions: bool, exit: Exit) -> Path {
    match exit {
        Exit::Failure => Path::Checked,
        _ if mentions => Path::Preserve,
        Exit::Success => Path::Discard,
        Exit::Next(next) => next,
    }
}

pub(crate) fn branches(a: Path, b: Path) -> Path {
    match (a, b) {
        (Path::Discard, _) | (_, Path::Discard) => Path::Discard,
        (Path::Preserve, _) | (_, Path::Preserve) => Path::Preserve,
        _ => b,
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
        (Unknown, Path::Checked | Path::Return) if bounded => return Path::Delay,
        (Unknown, Path::Discard) if bounded => return Path::Discard,
        // For opaque uses, computed waits stay unproven.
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
