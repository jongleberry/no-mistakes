use super::Value;
use no_mistakes_ts_facts::fx::FxHashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallbackKind {
    #[default]
    Safe,
    Awaited,
    RequestSource,
    Response,
    Request,
    Dialog,
    Route,
    PendingOp,
    ImmediateOp,
}

impl CallbackKind {
    // Only a matching registration on a tracked page establishes the event type.
    pub(super) fn without_event(self) -> Self {
        match self {
            Self::RequestSource | Self::Response | Self::Request | Self::Dialog | Self::Route => {
                Self::ImmediateOp
            }
            other => other,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct CallbackParamUse {
    pub unawaited: bool,
    pub kind: CallbackKind,
    pub is_async: bool,
}

pub struct NavigationCall {
    pub(in crate::test_flow) name: Arc<str>,
    pub callee: Value,
    pub args: Vec<Value>,
    pub(in crate::test_flow) destination: Option<usize>,
    pub(in crate::test_flow) awaited: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    StrictEq,
    StrictNeq,
    Add,
    Coercing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
    Coalesce,
}

pub enum ParamDefault {
    None,
    Literal(Value),
    EmptyObject,
    Opaque,
}

#[derive(Clone)]
pub enum StaticValue {
    Text(Arc<str>),
    Number(f64),
    Boolean(bool),
    Object(FxHashMap<Arc<str>, StaticValue>),
}

pub enum ChainHop {
    Static { name: String, optional: bool },
    Computed { key: Value, optional: bool },
}

impl ChainHop {
    pub(in crate::test_flow) fn is_optional(&self) -> bool {
        match self {
            Self::Static { optional, .. } | Self::Computed { optional, .. } => *optional,
        }
    }
}
