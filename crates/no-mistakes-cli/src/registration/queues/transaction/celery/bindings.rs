pub(super) use super::scope::tx_boundary_state;
use super::scope::{resolve_uncertain_attr, resolve_uncertain_call, CeleryUncertain};
use no_mistakes_dynamodb_engine::python::syntax::{kwarg, str_literal};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{Decorator, Expr, StmtImport, StmtImportFrom};
use std::collections::BTreeMap;

pub(super) type Scope = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Binding {
    Local,
    CeleryModule,
    CeleryCls,
    SharedTask,
    CeleryApp,
    Task(String),
    Module(String),
    TxBoundary,
    External,
    ExternalSharedTask,
    Uncertain(CeleryUncertain),
}

impl Binding {
    pub(super) fn is_external(&self) -> bool {
        matches!(
            self,
            Self::External | Self::ExternalSharedTask | Self::Module(_)
        )
    }
}

fn is_target_module_prefix(orig: &str, targets: &Targets<'_>) -> bool {
    targets
        .begins
        .iter()
        .chain(&targets.publishers)
        .any(|&(m, _)| m == orig || m.strip_prefix(orig).is_some_and(|r| r.starts_with('.')))
}

pub(super) fn apply_import(import: &StmtImport, scope: &mut Scope, targets: &Targets<'_>) {
    for alias in &import.names {
        let orig = alias.name.as_str();
        if let Some(asname) = &alias.asname {
            let b = (orig == "celery")
                .then_some(Binding::CeleryModule)
                .or_else(|| {
                    is_target_module_prefix(orig, targets).then(|| Binding::Module(orig.to_owned()))
                })
                .unwrap_or(Binding::External);
            scope.insert(asname.to_string(), b);
            continue;
        }
        let local = orig.split('.').next().unwrap_or(orig);
        if orig == "celery" || orig.starts_with("celery.") {
            scope.insert(local.to_owned(), Binding::CeleryModule);
        } else if is_target_module_prefix(orig, targets) {
            scope.insert(local.to_owned(), Binding::Module(local.to_owned()));
        } else if !orig.contains('.')
            || scope.get(local) != Some(&Binding::Module(local.to_owned()))
        {
            scope.insert(local.to_owned(), Binding::External);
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
        let local = alias.asname.as_ref().map_or(orig, |n| n.as_str());
        let binding = match (module, orig) {
            (Some("celery"), "Celery") => Binding::CeleryCls,
            (Some("celery"), "shared_task") => Binding::SharedTask,
            (Some(m), e) if targets.begins.contains(&(m, e)) => Binding::TxBoundary,
            (Some(m), e) if targets.publishers.contains(&(m, e)) => Binding::Task(e.to_owned()),
            (Some(m), e) if is_target_module_prefix(&format!("{m}.{e}"), targets) => {
                Binding::Module(format!("{m}.{e}"))
            }
            (_, "shared_task") => Binding::ExternalSharedTask,
            _ => Binding::External,
        };
        scope.insert(local.to_owned(), binding);
    }
}

pub(super) fn resolve_expr(expr: &Expr, scope: &Scope) -> Option<Binding> {
    match expr {
        Expr::Named(n) => resolve_expr(&n.value, scope),
        Expr::Name(name) => scope.get(name.id.as_str()).cloned(),
        Expr::Attribute(attr) => match resolve_expr(&attr.value, scope)? {
            Binding::Module(prefix) => Some(Binding::Module(format!("{prefix}.{}", attr.attr))),
            Binding::CeleryModule if attr.attr.as_str() == "current_app" => Some(Binding::External),
            Binding::Uncertain(u) => resolve_uncertain_attr(&u, attr.attr.as_str()),
            b if b.is_external() => Some(Binding::External),
            _ => None,
        },
        Expr::Call(call) => resolve_call(call, scope),
        _ => None,
    }
}

fn resolve_call(call: &ruff_python_ast::ExprCall, scope: &Scope) -> Option<Binding> {
    match call.func.as_ref() {
        Expr::Name(n) if scope.get(n.id.as_str()) == Some(&Binding::CeleryCls) => {
            Some(Binding::CeleryApp)
        }
        Expr::Attribute(a)
            if a.attr.as_str() == "Celery"
                && resolve_expr(&a.value, scope) == Some(Binding::CeleryModule) =>
        {
            Some(Binding::CeleryApp)
        }
        func => match resolve_expr(func, scope) {
            Some(Binding::Uncertain(u)) => resolve_uncertain_call(&u),
            Some(b) if b.is_external() => Some(Binding::External),
            _ => None,
        },
    }
}

pub(super) fn resolve_export(
    expr: &Expr,
    scope: &Scope,
    has_pair: impl Fn(&(&str, &str)) -> bool,
) -> Option<String> {
    match expr {
        Expr::Name(n) => match scope.get(n.id.as_str())? {
            Binding::Module(p) => p
                .rsplit_once('.')
                .and_then(|(m, e)| has_pair(&(m, e)).then(|| e.to_owned())),
            _ => None,
        },
        Expr::Attribute(a) => match resolve_expr(&a.value, scope)? {
            Binding::Module(m) => {
                has_pair(&(m.as_str(), a.attr.as_str())).then(|| a.attr.to_string())
            }
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn task_target(expr: &Expr, scope: &Scope, targets: &Targets<'_>) -> Option<String> {
    if let Some(Binding::Task(task)) = resolve_expr(expr, scope) {
        return Some(task);
    }
    resolve_export(expr, scope, |p| targets.publishers.contains(p))
}

pub(super) fn task_decorator_binding(
    decorators: &[Decorator],
    fn_name: &str,
    scope: &Scope,
) -> Option<Binding> {
    let task = |e: Option<String>| Some(Binding::Task(e.unwrap_or_else(|| fn_name.to_owned())));
    let (mut unanalyzable, mut uncertain) = (false, false);
    for dec in decorators {
        let (target, exp) = match &dec.expression {
            Expr::Call(c) => (c.func.as_ref(), kwarg(c, "name").and_then(str_literal)),
            other => (other, None),
        };
        match target {
            Expr::Name(n) => match scope.get(n.id.as_str()) {
                Some(Binding::SharedTask) => return task(exp),
                Some(Binding::ExternalSharedTask) => unanalyzable = true,
                Some(Binding::Uncertain(u)) if u.shared_task || u.external => uncertain = true,
                _ => {}
            },
            Expr::Attribute(a) => match (resolve_expr(&a.value, scope), a.attr.as_str()) {
                (Some(Binding::CeleryApp), "task")
                | (Some(Binding::CeleryModule), "task" | "shared_task") => return task(exp),
                (Some(Binding::Uncertain(u)), "task" | "shared_task")
                    if u.celery_app || u.celery_module || u.external =>
                {
                    uncertain = true;
                }
                (Some(b), "task" | "shared_task") if b.is_external() => unanalyzable = true,
                _ => {}
            },
            _ => {}
        }
    }
    if uncertain {
        Some(Binding::Uncertain(CeleryUncertain {
            task: true,
            ..Default::default()
        }))
    } else {
        unanalyzable.then_some(Binding::External)
    }
}
