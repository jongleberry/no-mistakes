use super::bindings::Binding;
use super::scope_flow::ScopeBinding;
use super::syntax::{pos_or_kwarg, str_literal, DYNAMO_METHODS};
use ruff_python_ast::ExprCall;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DynamoUncertain {
    pub(crate) boto3_module: bool,
    pub(crate) session_module: bool,
    pub(crate) dynamodb_module: bool,
    pub(crate) conditions_module: bool,
    pub(crate) client_fn: bool,
    pub(crate) resource_fn: bool,
    pub(crate) session_cls: bool,
    pub(crate) session: bool,
    pub(crate) key_cls: bool,
    pub(crate) attr_cls: bool,
    pub(crate) condition: bool,
    pub(crate) client: bool,
    pub(crate) resource: bool,
    pub(crate) table: bool,
    pub(crate) paginator: bool,
    pub(crate) page_iter_ops: BTreeSet<usize>,
    pub(crate) int_var: bool,
    pub(crate) random_module: bool,
    pub(crate) time_module: bool,
    pub(crate) builtin_range: bool,
}

impl DynamoUncertain {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn merge_with(&mut self, other: Self) {
        self.boto3_module |= other.boto3_module;
        self.session_module |= other.session_module;
        self.dynamodb_module |= other.dynamodb_module;
        self.conditions_module |= other.conditions_module;
        self.client_fn |= other.client_fn;
        self.resource_fn |= other.resource_fn;
        self.session_cls |= other.session_cls;
        self.session |= other.session;
        self.key_cls |= other.key_cls;
        self.attr_cls |= other.attr_cls;
        self.condition |= other.condition;
        self.client |= other.client;
        self.resource |= other.resource;
        self.table |= other.table;
        self.paginator |= other.paginator;
        self.page_iter_ops.extend(other.page_iter_ops);
        self.int_var |= other.int_var;
        self.random_module |= other.random_module;
        self.time_module |= other.time_module;
        self.builtin_range |= other.builtin_range;
    }
}

impl ScopeBinding for Binding {
    fn to_uncertain(&self) -> Self {
        let mut u = DynamoUncertain::default();
        match self {
            Self::Local | Self::NoneValue => {}
            Self::Boto3Module => u.boto3_module = true,
            Self::Boto3SessionModule => u.session_module = true,
            Self::Boto3DynamoDbModule => u.dynamodb_module = true,
            Self::ConditionsModule => u.conditions_module = true,
            Self::Boto3ClientFn => u.client_fn = true,
            Self::Boto3ResourceFn => u.resource_fn = true,
            Self::Boto3SessionCls => u.session_cls = true,
            Self::Session => u.session = true,
            Self::KeyCls => u.key_cls = true,
            Self::AttrCls => u.attr_cls = true,
            Self::Condition => u.condition = true,
            Self::Client => u.client = true,
            Self::Resource => u.resource = true,
            Self::Table(_) => u.table = true,
            Self::Paginator(_) => u.paginator = true,
            Self::PageIterator(idx) => {
                u.page_iter_ops.insert(*idx);
            }
            Self::IntVar(_) => u.int_var = true,
            Self::RandomModule => u.random_module = true,
            Self::TimeModule => u.time_module = true,
            Self::BuiltinRange => u.builtin_range = true,
            Self::Uncertain(existing) => return Self::Uncertain(existing.clone()),
        }
        Self::Uncertain(u)
    }

    fn merge_definite(&self, other: &Self) -> Option<Self> {
        if self == other {
            return Some(self.clone());
        }
        match (self, other) {
            (Self::IntVar(_), Self::IntVar(_)) => Some(Self::IntVar(None)),
            // A path with another local value leaves a local, not `None`.
            (Self::Local, Self::NoneValue) | (Self::NoneValue, Self::Local) => Some(Self::Local),
            _ => None,
        }
    }

    fn combine_uncertain(self, other: Self) -> Self {
        let (Self::Uncertain(mut a), Self::Uncertain(b)) =
            (self.to_uncertain(), other.to_uncertain())
        else {
            unreachable!("to_uncertain always returns Binding::Uncertain")
        };
        a.merge_with(b);
        Self::Uncertain(a)
    }
}

pub(crate) fn resolve_uncertain_attr(u: &DynamoUncertain, attr: &str) -> Option<Binding> {
    let mut next = DynamoUncertain::default();
    match attr {
        "session" if u.boto3_module => next.session_module = true,
        "dynamodb" if u.boto3_module => next.dynamodb_module = true,
        "conditions" if u.dynamodb_module => next.conditions_module = true,
        "client" if u.boto3_module => next.client_fn = true,
        "resource" if u.boto3_module => next.resource_fn = true,
        "Session" if u.boto3_module || u.session_module => next.session_cls = true,
        "Key" if u.conditions_module => next.key_cls = true,
        "Attr" if u.conditions_module => next.attr_cls = true,
        _ => {}
    }
    (!next.is_empty()).then_some(Binding::Uncertain(next))
}

pub(crate) fn resolve_uncertain_callee_call(
    u: &DynamoUncertain,
    service: Option<&str>,
) -> Option<Binding> {
    let mut next = DynamoUncertain::default();
    if service == Some("dynamodb") {
        next.client |= u.client_fn;
        next.resource |= u.resource_fn;
    }
    next.session |= u.session_cls;
    next.condition |= u.key_cls || u.attr_cls;
    (!next.is_empty()).then_some(Binding::Uncertain(next))
}

pub(crate) fn resolve_uncertain_method_call(
    u: &DynamoUncertain,
    attr: &str,
    call: &ExprCall,
    service: Option<&str>,
) -> Option<Binding> {
    let mut next = DynamoUncertain::default();
    if u.session && attr == "client" && service == Some("dynamodb") {
        next.client = true;
    }
    if u.session && attr == "resource" && service == Some("dynamodb") {
        next.resource = true;
    }
    if u.resource && attr == "Table" {
        next.table = true;
    }
    if u.client && attr == "get_paginator" {
        let op = pos_or_kwarg(call, 0, "operation_name").and_then(str_literal);
        if matches!(op.as_deref(), Some("scan" | "query") | None) {
            next.paginator = true;
        }
    }
    if u.condition {
        next.condition = true;
    }
    (!next.is_empty()).then_some(Binding::Uncertain(next))
}

pub(crate) fn is_uncertain_send(u: &DynamoUncertain, method: &str, call: &ExprCall) -> bool {
    if u.client
        && (DYNAMO_METHODS.contains(&method)
            || (method == "get_paginator"
                && pos_or_kwarg(call, 0, "operation_name")
                    .and_then(str_literal)
                    .is_none()))
    {
        return true;
    }
    if u.resource && matches!(method, "batch_get_item" | "batch_write_item") {
        return true;
    }
    if u.table
        && matches!(
            method,
            "scan" | "query" | "get_item" | "put_item" | "update_item" | "delete_item"
        )
    {
        return true;
    }
    u.paginator && method == "paginate"
}
