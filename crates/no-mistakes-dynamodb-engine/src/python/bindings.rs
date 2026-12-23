use super::syntax::{pos_or_kwarg, str_literal};
use super::uncertain::{
    resolve_uncertain_attr, resolve_uncertain_callee_call, resolve_uncertain_method_call,
    DynamoUncertain,
};
use crate::facts::{DynamoOpKind, StaticValue};
use ruff_python_ast::{Expr, ExprCall, Number, Operator, StmtImport, StmtImportFrom, UnaryOp};
use std::collections::BTreeMap;

pub use super::scope_flow::{bind_params, hide_target};

pub(crate) type Scope = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    Local,
    /// Bound to `None` and nothing else.
    NoneValue,
    Boto3Module,
    Boto3SessionModule,
    Boto3DynamoDbModule,
    ConditionsModule,
    Boto3ClientFn,
    Boto3ResourceFn,
    Boto3SessionCls,
    Session,
    KeyCls,
    AttrCls,
    Condition,
    Client,
    Resource,
    Table(StaticValue<String>),
    Paginator(DynamoOpKind),
    PageIterator(usize),
    IntVar(Option<u64>),
    TimeModule,
    RandomModule,
    BuiltinRange,
    Uncertain(DynamoUncertain),
}

pub(crate) fn apply_import(import: &StmtImport, scope: &mut Scope) {
    for alias in &import.names {
        let orig = alias.name.as_str();
        let local = alias.asname.as_ref().map_or_else(
            || orig.split('.').next().unwrap_or(orig),
            |name| name.as_str(),
        );
        scope.remove(local);
        let binding = match (alias.asname.as_ref(), orig) {
            (_, "time") => Some(Binding::TimeModule),
            (_, "random") => Some(Binding::RandomModule),
            (None, s) if s == "boto3" || s.starts_with("boto3.") => Some(Binding::Boto3Module),
            (Some(_), "boto3") => Some(Binding::Boto3Module),
            (Some(_), "boto3.session") => Some(Binding::Boto3SessionModule),
            (Some(_), "boto3.dynamodb") => Some(Binding::Boto3DynamoDbModule),
            (Some(_), "boto3.dynamodb.conditions") => Some(Binding::ConditionsModule),
            _ => None,
        };
        if let Some(binding) = binding {
            scope.insert(local.to_owned(), binding);
        }
    }
}

pub(crate) fn apply_import_from(import: &StmtImportFrom, scope: &mut Scope) {
    let module = (import.level == 0)
        .then_some(import.module.as_deref())
        .flatten();
    for alias in &import.names {
        let orig = alias.name.as_str();
        if orig == "*" {
            scope.clear();
            return;
        }
        let local = alias.asname.as_ref().map_or(orig, |name| name.as_str());
        scope.remove(local);
        let binding = match (module, orig) {
            (Some("boto3"), "client") => Some(Binding::Boto3ClientFn),
            (Some("boto3"), "resource") => Some(Binding::Boto3ResourceFn),
            (Some("boto3"), "session") => Some(Binding::Boto3SessionModule),
            (Some("boto3"), "dynamodb") => Some(Binding::Boto3DynamoDbModule),
            (Some("boto3" | "boto3.session"), "Session") => Some(Binding::Boto3SessionCls),
            (Some("boto3.dynamodb"), "conditions") => Some(Binding::ConditionsModule),
            (Some("boto3.dynamodb.conditions"), "Key") => Some(Binding::KeyCls),
            (Some("boto3.dynamodb.conditions"), "Attr") => Some(Binding::AttrCls),
            _ => None,
        };
        if let Some(binding) = binding {
            scope.insert(local.to_owned(), binding);
        }
    }
}

pub(crate) fn resolve_expr(expr: &Expr, scope: &Scope) -> Option<Binding> {
    match expr {
        Expr::NoneLiteral(_) => Some(Binding::NoneValue),
        Expr::Named(n) => resolve_expr(&n.value, scope),
        Expr::Name(name) => scope.get(name.id.as_str()).cloned(),
        Expr::Attribute(attr) => resolve_attribute(&attr.value, attr.attr.as_str(), scope),
        Expr::Call(call) => resolve_call(call, scope),
        Expr::NumberLiteral(num) if matches!(num.value, Number::Int(_)) => {
            Some(Binding::IntVar(super::syntax::int_literal(expr)))
        }
        Expr::UnaryOp(un) if un.op == UnaryOp::Invert => {
            combine_condition(resolve_expr(&un.operand, scope), None)
        }
        Expr::BinOp(bin) if matches!(bin.op, Operator::BitAnd | Operator::BitOr) => {
            combine_condition(
                resolve_expr(&bin.left, scope),
                resolve_expr(&bin.right, scope),
            )
        }
        _ => None,
    }
}

fn combine_condition(lhs: Option<Binding>, rhs: Option<Binding>) -> Option<Binding> {
    if matches!(lhs, Some(Binding::Condition)) || matches!(rhs, Some(Binding::Condition)) {
        return Some(Binding::Condition);
    }
    let is_unc = |b: &Option<Binding>| matches!(b, Some(Binding::Uncertain(u)) if u.condition);
    (is_unc(&lhs) || is_unc(&rhs)).then(|| {
        Binding::Uncertain(DynamoUncertain {
            condition: true,
            ..Default::default()
        })
    })
}

fn resolve_attribute(value: &Expr, attr: &str, scope: &Scope) -> Option<Binding> {
    match (resolve_expr(value, scope)?, attr) {
        (Binding::Uncertain(u), attr) => resolve_uncertain_attr(&u, attr),
        (Binding::Boto3Module, "session") => Some(Binding::Boto3SessionModule),
        (Binding::Boto3Module, "dynamodb") => Some(Binding::Boto3DynamoDbModule),
        (Binding::Boto3DynamoDbModule, "conditions") => Some(Binding::ConditionsModule),
        (Binding::Boto3Module, "client") => Some(Binding::Boto3ClientFn),
        (Binding::Boto3Module, "resource") => Some(Binding::Boto3ResourceFn),
        (Binding::Boto3Module | Binding::Boto3SessionModule, "Session") => {
            Some(Binding::Boto3SessionCls)
        }
        (Binding::ConditionsModule, "Key") => Some(Binding::KeyCls),
        (Binding::ConditionsModule, "Attr") => Some(Binding::AttrCls),
        _ => None,
    }
}

fn resolve_call(call: &ExprCall, scope: &Scope) -> Option<Binding> {
    let service = || pos_or_kwarg(call, 0, "service_name").and_then(str_literal);
    if let Some(callee) = resolve_expr(&call.func, scope) {
        return match callee {
            Binding::Boto3ClientFn if service().as_deref() == Some("dynamodb") => {
                Some(Binding::Client)
            }
            Binding::Boto3ResourceFn if service().as_deref() == Some("dynamodb") => {
                Some(Binding::Resource)
            }
            Binding::Boto3SessionCls => Some(Binding::Session),
            Binding::AttrCls | Binding::KeyCls => Some(Binding::Condition),
            Binding::Uncertain(u) => resolve_uncertain_callee_call(&u, service().as_deref()),
            _ => None,
        };
    }
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    let receiver = resolve_expr(&attr.value, scope)?;
    match (receiver, attr.attr.as_str()) {
        (Binding::Session, "client") if service().as_deref() == Some("dynamodb") => {
            Some(Binding::Client)
        }
        (Binding::Session, "resource") if service().as_deref() == Some("dynamodb") => {
            Some(Binding::Resource)
        }
        (Binding::Uncertain(u), method) => {
            resolve_uncertain_method_call(&u, method, call, service().as_deref())
        }
        (Binding::Resource, "Table") => {
            let table = pos_or_kwarg(call, 0, "name")
                .and_then(str_literal)
                .map_or(StaticValue::Unknown, StaticValue::Known);
            Some(Binding::Table(table))
        }
        (Binding::Client, "get_paginator") => {
            let op = pos_or_kwarg(call, 0, "operation_name").and_then(str_literal)?;
            match op.as_str() {
                "scan" => Some(Binding::Paginator(DynamoOpKind::PaginateScan)),
                "query" => Some(Binding::Paginator(DynamoOpKind::PaginateQuery)),
                _ => None,
            }
        }
        (Binding::Condition, _) => Some(Binding::Condition),
        _ => None,
    }
}

pub(super) fn initial_scope() -> Scope {
    Scope::from([("range".to_owned(), Binding::BuiltinRange)])
}
