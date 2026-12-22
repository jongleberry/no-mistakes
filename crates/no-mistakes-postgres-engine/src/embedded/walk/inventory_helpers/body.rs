use super::body_alias::bind_parameter;
use super::model::{ExecutorOrigin, InventoryEffect, InventoryHelper, InventoryHelpers};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, Statement};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

pub(super) enum BodySource<'b, 'a> {
    Block(&'b [Statement<'a>]),
    Expression(&'b Expression<'a>),
}

pub(super) struct ModuleContext<'a> {
    pub source: &'a str,
    pub scoped_factories: &'a HashSet<String>,
    pub imported_namespaces: &'a FxHashSet<String>,
    pub options: &'a crate::EmbeddedSqlOptions,
    pub functions: &'a super::super::resolve::LocalFunctions,
    pub module_sql: &'a FxHashMap<String, String>,
}

#[derive(Clone)]
pub(super) struct TrackedBinding {
    pub origin: ExecutorOrigin,
    pub callable_only: bool,
}

pub(super) struct BodyWalker<'a, 'out> {
    pub ctx: &'a ModuleContext<'a>,
    pub out: &'out mut InventoryHelpers,
    pub helper: InventoryHelper,
    pub tracked: Vec<FxHashMap<String, TrackedBinding>>,
    pub local_fns: Vec<FxHashMap<String, u32>>,
    pub local_sql: Vec<FxHashMap<String, String>>,
    pub shadowed_non_fns: Vec<FxHashSet<String>>,
    pub rest_name: Option<String>,
}

pub(super) fn summarize_function<'a>(
    ctx: &ModuleContext<'a>,
    params: &FormalParameters<'a>,
    body: BodySource<'_, 'a>,
    out: &mut InventoryHelpers,
) -> InventoryHelper {
    let mut initial = FxHashMap::default();
    let mut shadowed = FxHashSet::default();
    for (index, param) in params.items.iter().enumerate() {
        bind_parameter(&param.pattern, index, &mut initial, &mut shadowed);
    }
    let (rest_param, rest_name) = match &params.rest {
        Some(rest) => {
            let name = match &rest.rest.argument {
                BindingPattern::BindingIdentifier(id) => {
                    shadowed.insert(id.name.to_string());
                    Some(id.name.to_string())
                }
                _ => None,
            };
            (Some(params.items.len()), name)
        }
        None => (None, None),
    };
    let mut walker = BodyWalker {
        ctx,
        out,
        helper: InventoryHelper {
            rest_param,
            ..InventoryHelper::default()
        },
        tracked: vec![initial],
        local_fns: vec![FxHashMap::default()],
        local_sql: vec![FxHashMap::default()],
        shadowed_non_fns: vec![shadowed],
        rest_name,
    };
    for param in &params.items {
        walker.visit_binding_pattern(&param.pattern);
        if let Some(init) = &param.initializer {
            walker.visit_expression(init);
        }
    }
    match body {
        BodySource::Expression(expr) => walker.visit_expression(expr),
        BodySource::Block(stmts) => walker.walk_statements(stmts),
    }
    walker.helper
}

impl BodyWalker<'_, '_> {
    pub(super) fn push_scope(&mut self) {
        self.tracked.push(FxHashMap::default());
        self.local_fns.push(FxHashMap::default());
        self.local_sql.push(FxHashMap::default());
        self.shadowed_non_fns.push(FxHashSet::default());
    }

    pub(super) fn pop_scope(&mut self) {
        self.tracked.pop();
        self.local_fns.pop();
        self.local_sql.pop();
        self.shadowed_non_fns.pop();
    }

    pub(super) fn lookup_tracked(&self, name: &str) -> Option<&TrackedBinding> {
        for (tracked, shadowed) in self.tracked.iter().zip(&self.shadowed_non_fns).rev() {
            if let Some(binding) = tracked.get(name) {
                return Some(binding);
            }
            if shadowed.contains(name) {
                return None;
            }
        }
        None
    }

    pub(super) fn is_rest_name(&self, name: &str) -> bool {
        self.rest_name.as_deref() == Some(name)
            && !self
                .shadowed_non_fns
                .iter()
                .skip(1)
                .any(|scope| scope.contains(name))
    }

    pub(super) fn lookup_local_fn(&self, name: &str) -> Option<u32> {
        for (fns, shadowed) in self.local_fns.iter().zip(&self.shadowed_non_fns).rev() {
            if let Some(&start) = fns.get(name) {
                return Some(start);
            }
            if shadowed.contains(name) {
                return None;
            }
        }
        None
    }

    pub(super) fn is_shadowed_non_fn(&self, name: &str) -> bool {
        for (fns, shadowed) in self.local_fns.iter().zip(&self.shadowed_non_fns).rev() {
            if fns.contains_key(name) {
                return false;
            }
            if shadowed.contains(name) {
                return true;
            }
        }
        false
    }

    pub(super) fn lookup_sql(&self, name: &str) -> Option<String> {
        self.local_sql
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .or_else(|| self.ctx.module_sql.get(name).cloned())
    }

    pub(super) fn mark_unresolved(&mut self, origin: ExecutorOrigin) {
        let effect = InventoryEffect::Unresolved { origin };
        if !self.helper.effects.contains(&effect) {
            self.helper.effects.push(effect);
        }
    }
}
