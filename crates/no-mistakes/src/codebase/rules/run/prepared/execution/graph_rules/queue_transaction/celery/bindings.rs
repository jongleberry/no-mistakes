use no_mistakes_dynamodb_engine::python::bindings::hide_target;
use no_mistakes_dynamodb_engine::python::syntax::{kwarg, str_literal};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{Decorator, Expr, StmtImport, StmtImportFrom};
use std::collections::BTreeMap;

pub(super) type Scope = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Binding {
    CeleryModule,
    CeleryCls,
    SharedTask,
    CeleryApp,
    Task(String),
    Module(String),
    TxBoundary,
}

fn is_target_module_prefix(orig: &str, targets: &Targets<'_>) -> bool {
    let matches_mod = |m: &str| {
        m == orig
            || m.strip_prefix(orig)
                .is_some_and(|rest| rest.starts_with('.'))
    };
    targets.begins.iter().any(|&(m, _)| matches_mod(m))
        || targets.publishers.iter().any(|&(m, _)| matches_mod(m))
}

pub(super) fn apply_import(import: &StmtImport, scope: &mut Scope, targets: &Targets<'_>) {
    for alias in &import.names {
        let orig = alias.name.as_str();
        if let Some(asname) = &alias.asname {
            let local = asname.as_str();
            scope.remove(local);
            if orig == "celery" {
                scope.insert(local.to_owned(), Binding::CeleryModule);
            } else if is_target_module_prefix(orig, targets) {
                scope.insert(local.to_owned(), Binding::Module(orig.to_owned()));
            }
            continue;
        }
        let local = orig.split('.').next().unwrap_or(orig);
        if orig == "celery" {
            scope.insert(local.to_owned(), Binding::CeleryModule);
        } else if is_target_module_prefix(orig, targets) {
            scope.insert(local.to_owned(), Binding::Module(local.to_owned()));
        } else if !orig.contains('.')
            || scope.get(local) != Some(&Binding::Module(local.to_owned()))
        {
            scope.remove(local);
        }
    }
}

pub(super) fn apply_import_from(import: &StmtImportFrom, scope: &mut Scope, targets: &Targets<'_>) {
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
            (Some("celery"), "Celery") => Some(Binding::CeleryCls),
            (Some("celery"), "shared_task") => Some(Binding::SharedTask),
            (Some(m), e) if targets.begins.contains(&(m, e)) => Some(Binding::TxBoundary),
            (Some(m), e) if targets.publishers.contains(&(m, e)) => {
                Some(Binding::Task(e.to_owned()))
            }
            (Some(m), e) => {
                let full = format!("{m}.{e}");
                is_target_module_prefix(&full, targets).then_some(Binding::Module(full))
            }
            _ => None,
        };
        if let Some(binding) = binding {
            scope.insert(local.to_owned(), binding);
        }
    }
}

pub(super) fn resolve_expr(expr: &Expr, scope: &Scope) -> Option<Binding> {
    match expr {
        Expr::Name(name) => scope.get(name.id.as_str()).cloned(),
        Expr::Attribute(attr) => match resolve_expr(&attr.value, scope)? {
            Binding::Module(prefix) => Some(Binding::Module(format!("{prefix}.{}", attr.attr))),
            _ => None,
        },
        Expr::Call(call) => match call.func.as_ref() {
            Expr::Name(name) if scope.get(name.id.as_str()) == Some(&Binding::CeleryCls) => {
                Some(Binding::CeleryApp)
            }
            Expr::Attribute(attr)
                if attr.attr.as_str() == "Celery"
                    && resolve_expr(&attr.value, scope) == Some(Binding::CeleryModule) =>
            {
                Some(Binding::CeleryApp)
            }
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn is_tx_boundary(expr: &Expr, scope: &Scope, targets: &Targets<'_>) -> bool {
    let target = match expr {
        Expr::Call(call) => call.func.as_ref(),
        other => other,
    };
    match target {
        Expr::Name(name) => match scope.get(name.id.as_str()) {
            Some(Binding::TxBoundary) => true,
            Some(Binding::Module(path)) => path
                .rsplit_once('.')
                .is_some_and(|pair| targets.begins.contains(&pair)),
            _ => false,
        },
        Expr::Attribute(attr) => matches!(
            resolve_expr(&attr.value, scope),
            Some(Binding::Module(m)) if targets.begins.contains(&(m.as_str(), attr.attr.as_str()))
        ),
        _ => false,
    }
}

pub(super) fn task_target(expr: &Expr, scope: &Scope, targets: &Targets<'_>) -> Option<String> {
    match expr {
        Expr::Name(name) => match scope.get(name.id.as_str())? {
            Binding::Task(task) => Some(task.clone()),
            Binding::Module(path) => path
                .rsplit_once('.')
                .and_then(|(m, e)| targets.publishers.contains(&(m, e)).then(|| e.to_owned())),
            _ => None,
        },
        Expr::Attribute(attr) => match resolve_expr(&attr.value, scope)? {
            Binding::Module(module) => targets
                .publishers
                .contains(&(module.as_str(), attr.attr.as_str()))
                .then(|| attr.attr.to_string()),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn task_decorator_name(
    decorators: &[Decorator],
    fn_name: &str,
    scope: &Scope,
) -> Option<String> {
    for dec in decorators {
        let (target, explicit) = match &dec.expression {
            Expr::Call(call) => (
                call.func.as_ref(),
                kwarg(call, "name").and_then(str_literal),
            ),
            other => (other, None),
        };
        let is_task = match target {
            Expr::Name(name) => scope.get(name.id.as_str()) == Some(&Binding::SharedTask),
            Expr::Attribute(attr) => matches!(
                (resolve_expr(&attr.value, scope), attr.attr.as_str()),
                (Some(Binding::CeleryApp), "task")
                    | (Some(Binding::CeleryModule), "task" | "shared_task")
            ),
            _ => false,
        };
        if is_task {
            return Some(explicit.unwrap_or_else(|| fn_name.to_owned()));
        }
    }
    None
}

pub(super) fn assign(target: &Expr, bound: Option<Binding>, scope: &mut Scope) {
    match (target, bound) {
        (Expr::Name(name), Some(binding)) => {
            scope.insert(name.id.to_string(), binding);
        }
        _ => hide_target(target, scope),
    }
}
