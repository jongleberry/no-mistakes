use super::body_alias::bind_parameter;
use super::{ExecutorOrigin, InventoryHelper, InventoryHelpers};
use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, Statement};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

pub(super) enum BodySource<'b, 'a> {
    Block(&'b [Statement<'a>]),
    Expression(&'b Expression<'a>),
}

pub(super) struct ModuleContext<'a> {
    pub executor_bindings: &'a HashSet<String>,
    pub errors: &'a crate::fx::FxHashSet<u32>,
    pub imported_namespaces: &'a crate::fx::FxHashSet<String>,
    pub library: &'a crate::fx::FxHashSet<String>,
    pub library_statements: &'a super::library_statements::LibraryStatements,
    /// Local names of library functions that open a transaction.
    pub openers: &'a crate::fx::FxHashSet<String>,
    /// Declaration starts of the transactions to track, empty for helper summaries.
    pub opened: &'a crate::fx::FxHashSet<u32>,
    pub module_objects: &'a super::ModuleObjects,
    pub object_changes: &'a super::object_changes::ObjectChanges,
    /// Names that do not prove that a parameter is another executor.
    pub derived: &'a crate::fx::FxHashSet<String>,
    pub unused_results: &'a crate::fx::FxHashSet<(u32, u32)>,
    pub sql_names: &'a super::SqlNames,
    pub value_uses: &'a crate::fx::FxHashSet<(u32, u32)>,
    pub identity_stores: &'a crate::fx::FxHashSet<(u32, u32)>,
}

#[derive(Clone)]
pub(super) struct TrackedBinding {
    pub origin: ExecutorOrigin,
    pub callable_only: bool,
    /// The place that hands the executor on: a copy, `{ ...options }`, or a property
    /// that holds an options object. A gap is reported there, so it has one place.
    pub gap: Option<(u32, u32)>,
}

#[derive(Clone)]
pub(super) enum ScopeBinding {
    Tracked(TrackedBinding),
    LocalFn(u32),
    Imported(super::HelperCallee),
    /// An object built once whose properties are known.
    Options(super::library_built::Built),
    Statement(Option<(ExecutorOrigin, (u32, u32))>),
    /// A parameter whose value is older than any transaction in scope.
    Parameter,
    Unknown,
}

pub(super) struct BodyWalker<'a, 'out> {
    pub ctx: &'a ModuleContext<'a>,
    pub out: &'out mut InventoryHelpers,
    pub helper: InventoryHelper,
    pub scopes: Vec<FxHashMap<String, ScopeBinding>>,
    pub own_scope_index: usize,
    pub rest_name: Option<String>,
    pub nested_fn_depth: usize,
}

pub(super) fn summarize_function<'a>(
    ctx: &ModuleContext<'a>,
    params: &FormalParameters<'a>,
    body: BodySource<'_, 'a>,
    enclosing: &[FxHashMap<String, ScopeBinding>],
    out: &mut InventoryHelpers,
) -> InventoryHelper {
    let mut initial = FxHashMap::default();
    for (index, param) in params.items.iter().enumerate() {
        bind_parameter(&param.pattern, index, &mut initial);
    }
    let (rest_param, rest_name) = match &params.rest {
        Some(rest) => {
            super::super::resolve::for_each_bound_name(&rest.rest.argument, &mut |name| {
                initial.insert(name.to_owned(), ScopeBinding::Unknown);
            });
            let name = match &rest.rest.argument {
                BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
                _ => None,
            };
            (Some(params.items.len()), name)
        }
        None => (None, None),
    };
    let own_scope_index = enclosing.len();
    let mut scopes = enclosing.to_vec();
    scopes.push(initial);
    let mut walker = BodyWalker {
        ctx,
        out,
        helper: InventoryHelper {
            read_only_guard: InventoryHelper::prove_guard(params, &body, ctx.errors),
            rest_param,
            ..InventoryHelper::default()
        },
        scopes,
        own_scope_index,
        rest_name,
        nested_fn_depth: 0,
    };
    for param in &params.items {
        walker.visit_binding_pattern(&param.pattern);
        if let Some(init) = &param.initializer {
            walker.visit_expression(init);
        }
    }
    match body {
        BodySource::Expression(expr) => {
            walker.record_returned(expr);
            walker.visit_quiet(expr);
        }
        BodySource::Block(stmts) => walker.walk_statements(stmts),
    }
    walker.helper
}

impl BodyWalker<'_, '_> {
    pub(super) fn push_scope(&mut self) {
        self.scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn bind_in_scope(&mut self, name: String, binding: ScopeBinding) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, binding);
        }
    }

    pub(super) fn enclosing_scopes(&self) -> Vec<FxHashMap<String, ScopeBinding>> {
        self.scopes
            .iter()
            .map(|scope| {
                scope
                    .iter()
                    .map(|(name, binding)| {
                        let mapped = match binding {
                            ScopeBinding::Tracked(_)
                            | ScopeBinding::Options(..)
                            | ScopeBinding::Parameter => ScopeBinding::Unknown,
                            other => other.clone(),
                        };
                        (name.clone(), mapped)
                    })
                    .collect()
            })
            .collect()
    }

    pub(super) fn lookup_binding(&self, name: &str) -> Option<&ScopeBinding> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    pub(super) fn lookup_tracked(&self, name: &str) -> Option<&TrackedBinding> {
        match self.lookup_binding(name) {
            Some(ScopeBinding::Tracked(binding)) => Some(binding),
            _ => None,
        }
    }

    pub(super) fn lookup_local_fn(&self, name: &str) -> Option<u32> {
        match self.lookup_binding(name) {
            Some(ScopeBinding::LocalFn(start)) => Some(*start),
            _ => None,
        }
    }

    /// Whether `name` is bound in the module itself. Only the walk of a whole file
    /// has that scope; a helper summary starts at its own parameters.
    pub(super) fn module_level(&self, name: &str) -> bool {
        !self.ctx.opened.is_empty()
            && self
                .scopes
                .iter()
                .rposition(|scope| scope.contains_key(name))
                == Some(0)
    }

    pub(super) fn is_shadowed_non_fn(&self, name: &str) -> bool {
        !matches!(
            self.lookup_binding(name),
            None | Some(ScopeBinding::LocalFn(_))
        )
    }

    pub(super) fn is_rest_name(&self, name: &str) -> bool {
        self.rest_name.as_deref() == Some(name)
            && !self
                .scopes
                .iter()
                .skip(self.own_scope_index + 1)
                .any(|scope| scope.contains_key(name))
    }
}
