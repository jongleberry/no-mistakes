use super::{FxHashMap, ResolvedCallTarget, CallableId, ValueExpression};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum FlowValue {
    Uncallable,
    /// Sparse escaped uncertainty widens canonical targets, not authored branches.
    Possible(Box<FlowValue>),
    Choice(Vec<FlowValue>),
    TypedObject {
        executor: Box<FlowValue>,
        properties: FxHashMap<String, FlowValue>,
    },
    Provenance {
        executor: Box<FlowValue>,
        typed: Vec<(String, String)>,
        members: Vec<(String, String, String)>,
        receiver_factories: Vec<(String, String)>,
    },
    Promise(Box<FlowValue>),
    Bound {
        target: Box<FlowValue>,
        arguments: Vec<BoundArguments>,
    },
    // Keep the local source through object fields until a member selects an export.
    CallbackNamespace {
        file: std::path::PathBuf,
        specifier: String,
        export_path: String,
    },
    CallbackObject {
        value: Box<FlowValue>,
        specifier: String,
        export_path: String,
    },
    Target(ResolvedCallTarget),
    Returned {
        factory: Vec<(String, String)>,
        executor: Box<FlowValue>,
        receiver: Option<ResolvedCallTarget>,
    },
    Callable {
        file: std::path::PathBuf,
        scope: String,
        id: CallableId,
    },
    Object {
        null_prototype: bool,
        file: std::path::PathBuf,
        fields: std::sync::Arc<FxHashMap<String, ValueExpression>>,
    },
    Array {
        file: std::path::PathBuf,
        fields: std::sync::Arc<FxHashMap<String, ValueExpression>>,
    },
    Undefined,
    Null,
    Unknown,
    NonNullishUnknown,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum BoundArguments {
    Known {
        file: std::path::PathBuf,
        arguments: std::sync::Arc<Vec<ValueExpression>>,
        spread_at: Option<usize>,
        defined_literals: Vec<usize>,
    },
    Opaque,
}

impl FlowValue {
    // Metadata must not change ordinary value-flow operations.
    pub(super) fn map_executor(self, operation: impl FnOnce(Self) -> Self) -> Self {
        match self {
            Self::Provenance {
                executor,
                typed,
                members,
                receiver_factories,
            } => Self::Provenance {
                executor: Box::new(executor.map_executor(operation)),
                typed,
                members,
                receiver_factories,
            },
            Self::Possible(value) => Self::Possible(Box::new(value.map_executor(operation))),
            Self::TypedObject {
                executor,
                properties,
            } => Self::TypedObject {
                executor: Box::new(executor.map_executor(operation)),
                properties,
            },
            value => operation(value),
        }
    }
    pub(super) fn executor(&self) -> &Self {
        match self {
            Self::Provenance { executor, .. }
            | Self::TypedObject { executor, .. }
            | Self::Possible(executor) => executor.executor(),
            value => value,
        }
    }
    pub(super) fn is_undefined(&self) -> bool {
        matches!(self.executor(), Self::Undefined)
    }
    pub(super) fn may_be_nullish(&self) -> bool {
        match self.executor() {
            Self::Undefined | Self::Null | Self::Unknown => true,
            Self::Returned { executor, .. } => executor.may_be_nullish(),
            Self::Choice(values) => values.iter().any(Self::may_be_nullish),
            _ => false,
        }
    }
    pub(super) fn without_nullish(self) -> Self {
        self.map_executor(|value| match value {
            Self::Unknown => Self::NonNullishUnknown,
            Self::Returned {
                factory,
                executor,
                receiver,
            } => Self::Returned {
                factory,
                executor: Box::new(executor.without_nullish()),
                receiver,
            },
            Self::Choice(values) => Self::Choice(
                values
                    .into_iter()
                    .filter(|value| !matches!(value.executor(), Self::Undefined | Self::Null))
                    .map(Self::without_nullish)
                    .collect(),
            ),
            value => value,
        })
    }
    pub(super) fn awaited(self) -> Self {
        self.map_executor(|value| match value {
            Self::Promise(inner) => inner.awaited(),
            value => value,
        })
    }
}
