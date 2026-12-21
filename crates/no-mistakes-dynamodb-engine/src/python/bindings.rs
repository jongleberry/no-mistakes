use super::syntax::{pos_or_kwarg, str_literal};
use crate::facts::{DynamoOpKind, StaticValue};
use ruff_python_ast::{Expr, Parameters, StmtImport, StmtImportFrom};
use std::collections::BTreeMap;

pub(crate) type Scope = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    Boto3Module,
    TimeModule,
    BuiltinRange,
    Boto3ClientFn,
    Boto3ResourceFn,
    Boto3SessionCls,
    Session,
    KeyCls,
    Client,
    Resource,
    Table(StaticValue<String>),
    Paginator(DynamoOpKind),
}

pub(crate) fn apply_import(import: &StmtImport, scope: &mut Scope) {
    for alias in &import.names {
        let orig = alias.name.as_str();
        let local = alias.asname.as_ref().map_or_else(
            || orig.split('.').next().unwrap_or(orig),
            |name| name.as_str(),
        );
        scope.remove(local);
        if orig == "time" {
            scope.insert(local.to_owned(), Binding::TimeModule);
        }
        if orig == "boto3" || orig == "boto3.session" {
            scope.insert(local.to_owned(), Binding::Boto3Module);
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
            (Some("boto3" | "boto3.session"), "Session") => Some(Binding::Boto3SessionCls),
            (Some("boto3.dynamodb.conditions"), "Key") => Some(Binding::KeyCls),
            _ => None,
        };
        if let Some(binding) = binding {
            scope.insert(local.to_owned(), binding);
        }
    }
}

pub(crate) fn resolve_expr(expr: &Expr, scope: &Scope) -> Option<Binding> {
    match expr {
        Expr::Name(name) => scope.get(name.id.as_str()).cloned(),
        Expr::Call(call) => resolve_call(call, scope),
        _ => None,
    }
}

fn resolve_call(call: &ruff_python_ast::ExprCall, scope: &Scope) -> Option<Binding> {
    let service = || pos_or_kwarg(call, 0, "service_name").and_then(str_literal);
    match call.func.as_ref() {
        Expr::Name(name) => match scope.get(name.id.as_str())? {
            Binding::Boto3ClientFn if service().as_deref() == Some("dynamodb") => {
                Some(Binding::Client)
            }
            Binding::Boto3ResourceFn if service().as_deref() == Some("dynamodb") => {
                Some(Binding::Resource)
            }
            Binding::Boto3SessionCls => Some(Binding::Session),
            _ => None,
        },
        Expr::Attribute(attr) => {
            let receiver = resolve_expr(&attr.value, scope)?;
            match (receiver, attr.attr.as_str()) {
                (Binding::Boto3Module | Binding::Session, "client")
                    if service().as_deref() == Some("dynamodb") =>
                {
                    Some(Binding::Client)
                }
                (Binding::Boto3Module | Binding::Session, "resource")
                    if service().as_deref() == Some("dynamodb") =>
                {
                    Some(Binding::Resource)
                }
                (Binding::Boto3Module, "Session") => Some(Binding::Session),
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
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn hide_params<T>(params: &Parameters, scope: &mut BTreeMap<String, T>) {
    for param in &params.posonlyargs {
        scope.remove(param.parameter.name.as_str());
    }
    for param in &params.args {
        scope.remove(param.parameter.name.as_str());
    }
    for param in &params.kwonlyargs {
        scope.remove(param.parameter.name.as_str());
    }
    if let Some(vararg) = &params.vararg {
        scope.remove(vararg.name.as_str());
    }
    if let Some(kwarg) = &params.kwarg {
        scope.remove(kwarg.name.as_str());
    }
}

pub fn hide_target<T>(target: &Expr, scope: &mut BTreeMap<String, T>) {
    match target {
        Expr::Name(name) => {
            scope.remove(name.id.as_str());
        }
        Expr::Tuple(tuple) => {
            for elt in &tuple.elts {
                hide_target(elt, scope);
            }
        }
        Expr::List(list) => {
            for elt in &list.elts {
                hide_target(elt, scope);
            }
        }
        Expr::Starred(starred) => hide_target(&starred.value, scope),
        _ => {}
    }
}
