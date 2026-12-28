use super::bindings::{Binding, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::{hide_target, ScopeBinding};
use ruff_python_ast::Expr;
use std::{collections::BTreeSet, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TxState {
    None,
    Definite,
    Uncertain,
}

impl TxState {
    pub(super) fn is_active(self) -> bool {
        self != Self::None
    }
    pub(super) fn enter(self, kind: TxState) -> Self {
        match (self, kind) {
            (Self::Definite, _) | (_, Self::Definite) => Self::Definite,
            (Self::Uncertain, _) | (_, Self::Uncertain) => Self::Uncertain,
            (Self::None, Self::None) => Self::None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CeleryUncertain {
    pub(super) tx_boundary: bool,
    pub(super) module_prefixes: BTreeSet<String>,
    pub(super) celery_module: bool,
    pub(super) celery_cls: bool,
    pub(super) shared_task: bool,
    pub(super) celery_app: bool,
    pub(super) task: bool,
    pub(super) bound_task: bool,
    pub(super) helpers: BTreeSet<super::bindings::Helper>,
    pub(super) external: bool,
    pub(super) module_argument: bool,
    pub(super) mutable_global: bool,
    pub(super) changed_by_skip: bool,
    pub(super) dynamic_bind: bool,
    pub(super) deferred: super::generators::Origins,
}

impl CeleryUncertain {
    pub(super) fn is_empty(&self) -> bool {
        !self.tx_boundary
            && self.module_prefixes.is_empty()
            && !self.celery_module
            && !self.celery_cls
            && !self.shared_task
            && !self.celery_app
            && self.helpers.is_empty()
            && self.deferred.is_empty()
            && !self.task
            && !self.external
            && !self.module_argument
    }

    pub(super) fn merge_with(&mut self, other: Self) {
        self.tx_boundary |= other.tx_boundary;
        self.module_prefixes.extend(other.module_prefixes);
        self.celery_module |= other.celery_module;
        self.celery_cls |= other.celery_cls;
        self.shared_task |= other.shared_task;
        self.celery_app |= other.celery_app;
        self.helpers.extend(other.helpers);
        Rc::make_mut(&mut self.deferred).extend(Rc::unwrap_or_clone(other.deferred));
        self.task |= other.task;
        self.bound_task |= other.bound_task;
        self.external |= other.external;
        self.module_argument |= other.module_argument;
        self.mutable_global |= other.mutable_global;
        self.changed_by_skip |= other.changed_by_skip;
        self.dynamic_bind |= other.dynamic_bind;
    }
}

impl ScopeBinding for Binding {
    fn to_uncertain(&self) -> Self {
        let mut u = CeleryUncertain::default();
        match self {
            Self::Local | Self::Reiterable => {}
            Self::Deferred(body) => {
                body.clone().insert(&mut u.deferred);
            }
            Self::ModuleArgument => u.module_argument = true,
            Self::CeleryModule => u.celery_module = true,
            Self::CeleryCls => u.celery_cls = true,
            Self::SharedTask => u.shared_task = true,
            Self::CeleryApp => u.celery_app = true,
            Self::Task(_) => u.task = true,
            Self::BoundTask(_) => {
                u.task = true;
                u.bound_task = true;
            }
            Self::Helper(id) => {
                u.helpers.insert(*id);
            }
            Self::Module(prefix) => {
                u.module_prefixes.insert(prefix.clone());
            }
            Self::TxBoundary => u.tx_boundary = true,
            Self::External | Self::Argument => u.external = true,
            Self::ExternalSharedTask => {
                u.external = true;
                u.shared_task = true;
            }
            Self::Uncertain(existing) => return Self::Uncertain(existing.clone()),
        }
        Self::Uncertain(u)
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

pub(super) fn resolve_uncertain_attr(u: &CeleryUncertain, attr: &str) -> Option<Binding> {
    let mut next = CeleryUncertain::default();
    for prefix in &u.module_prefixes {
        next.module_prefixes.insert(format!("{prefix}.{attr}"));
    }
    if u.celery_module && attr == "Celery" {
        next.celery_cls = true;
    }
    if u.celery_module && attr == "current_app" {
        next.celery_app = true;
    }
    if u.celery_module && matches!(attr, "task" | "shared_task") {
        next.shared_task = true;
    }
    if u.celery_app && attr == "task" {
        next.shared_task = true;
    }
    next.external |= u.external;
    next.celery_app |= u.celery_app;
    next.task |= u.task;
    (!next.is_empty()).then_some(Binding::Uncertain(next))
}

pub(super) fn resolve_uncertain_call(
    u: &CeleryUncertain,
    mut next: CeleryUncertain,
) -> Option<Binding> {
    next.celery_app |= u.celery_cls;
    next.external |= u.external;
    next.celery_app |= u.celery_app;
    next.task |= u.task;
    next.shared_task |= u.shared_task;
    (!next.is_empty()).then_some(Binding::Uncertain(next))
}

pub(super) fn uncertain_matches_pair(
    u: &CeleryUncertain,
    has_pair: impl Fn(&(&str, &str)) -> bool,
) -> bool {
    u.module_prefixes
        .iter()
        .any(|p| p.rsplit_once('.').is_some_and(|pair| has_pair(&pair)))
}

pub(super) fn tx_boundary_state(
    expr: &Expr,
    scope: &Scope,
    targets: &no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets<'_>,
) -> TxState {
    let target = match expr {
        Expr::Call(call) => call.func.as_ref(),
        other => other,
    };
    if matches!(target, Expr::Name(n) if scope.get(n.id.as_str()) == Some(&Binding::TxBoundary))
        || super::bindings::resolve_export(target, scope, |p| targets.begins.contains(p)).is_some()
    {
        return TxState::Definite;
    }
    match super::bindings::resolve_expr(target, scope) {
        Some(Binding::Uncertain(u))
            if u.tx_boundary || uncertain_matches_pair(&u, |p| targets.begins.contains(p)) =>
        {
            TxState::Uncertain
        }
        _ => TxState::None,
    }
}

pub(super) fn assign(target: &Expr, bound: Option<Binding>, scope: &mut Scope) {
    match target {
        Expr::Name(name) => {
            scope.insert(name.id.to_string(), bound.unwrap_or(Binding::Local));
        }
        _ => hide_target(target, scope),
    }
}
