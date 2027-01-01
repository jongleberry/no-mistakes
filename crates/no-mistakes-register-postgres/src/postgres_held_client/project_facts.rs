use super::project_calls::project_arg_expr;
use super::project_facts_bun::bun_redis_construct_at;
use no_mistakes_core::codebase::dependencies::extract::{
    InvocationKind, ValueFlowFacts, ValueProjection,
};
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{
    ArgExpr, BindingConstruct, ClosureGuard, ConstructSite, FileId, HeldCheckout, ImportBinding,
    LocalAlias, ReturnExpr,
};

pub(super) fn construct_sites_by_offset(
    sites: &[ResolvedCallSite],
) -> FxHashMap<u32, &ResolvedCallSite> {
    sites
        .iter()
        .filter(|site| site.invocation == InvocationKind::Construct)
        .map(|site| (site.offset, site))
        .collect()
}

pub(super) fn project_binding_constructs(
    flow: &ValueFlowFacts,
    imports: &FxHashMap<String, ImportBinding>,
    module_callables: &FxHashMap<String, u32>,
    construct_sites: &FxHashMap<u32, &ResolvedCallSite>,
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> Vec<BindingConstruct> {
    let mut out = Vec::new();
    for ((scope, name), &(start, _end)) in &flow.held_client.binding_constructs {
        let construct = project_construct_at(start, construct_sites, resolve_spec)
            .or_else(|| bun_redis_construct_at(start, flow, imports, module_callables));
        if let Some(construct) = construct {
            out.push(BindingConstruct {
                scope: *scope,
                name: name.clone(),
                construct,
            });
        }
    }
    out
}

pub(super) fn project_callable_returns(
    flow: &ValueFlowFacts,
    construct_sites: &FxHashMap<u32, &ResolvedCallSite>,
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> FxHashMap<u32, Vec<ReturnExpr>> {
    let mut returns: FxHashMap<u32, Vec<ReturnExpr>> = FxHashMap::default();
    for (owner, value) in &flow.returns {
        let expr = project_arg_expr(value);
        if !matches!(expr, ArgExpr::Unknown) {
            returns
                .entry(owner.0)
                .or_default()
                .push(ReturnExpr::Expr(expr));
        }
    }
    for (owner, spans) in &flow.held_client.return_constructs {
        for &(start, _end) in spans {
            if let Some(construct) = project_construct_at(start, construct_sites, resolve_spec) {
                returns
                    .entry(owner.0)
                    .or_default()
                    .push(ReturnExpr::Construct(construct));
            }
        }
    }
    returns
}

pub(super) fn project_held_checkouts(flow: &ValueFlowFacts) -> Vec<HeldCheckout> {
    flow.held_client
        .checkouts
        .iter()
        .map(|c| HeldCheckout {
            owner: c.owner.map(|id| id.0),
            client_names: c.client_names.clone(),
            client_scopes: c.client_scopes.clone(),
            hidden_names: c.hidden_names.clone(),
            hidden_scopes: c.hidden_scopes.clone(),
            connect_offset: c.connect_call_start,
            hold_start: c.hold_start,
            hold_end: c.hold_end,
            factory_end_methods: c.factory_end_methods.as_deref().map(|m| m.to_vec()),
        })
        .collect()
}

pub(super) fn project_closure_guards(flow: &ValueFlowFacts) -> Vec<ClosureGuard> {
    flow.held_client
        .closure_guards
        .iter()
        .filter_map(|guard| {
            let param = flow
                .parameters
                .iter()
                .find(|p| p.owner == guard.owner && p.name == guard.name);
            let overwritten = match param {
                Some(parameter) => parameter
                    .invalidated_at
                    .is_some_and(|at| at < guard.last_release),
                None => flow
                    .held_client
                    .capture_writes
                    .get(&guard.owner)
                    .and_then(|writes| writes.get(guard.name.as_str()))
                    .is_some_and(|writes| {
                        writes.iter().any(|&at| {
                            // A write after release in one arm can precede another
                            // arm's release in source order.
                            let regions = &guard.released_regions;
                            let i = regions.partition_point(|&(_, end)| end <= at);
                            at < guard.last_release
                                && !guard.exited_regions.iter().any(|&(s, e)| s <= at && at < e)
                                && regions.get(i).is_none_or(|&(start, _)| at < start)
                        })
                    }),
            };
            if flow
                .bindings
                .iter()
                .any(|b| b.owner == Some(guard.owner) && b.name == guard.name)
                || overwritten
            {
                return None;
            }
            let properties = param
                .into_iter()
                .flat_map(|p| &p.projection)
                .map(|step| match step {
                    ValueProjection::Member(key) => Some(key.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some(ClosureGuard {
                properties,
                parameter: param.map(|p| p.index),
                owner: guard.owner.0,
                name: guard.name.clone(),
                name_scope: guard.name_scope,
                immediate_call: guard.immediate_call,
                requires_checkout: guard.requires_checkout,
                after_release: guard.after_release.clone(),
            })
        })
        .collect()
}

pub(super) fn project_construct_at(
    start: u32,
    construct_sites: &FxHashMap<u32, &ResolvedCallSite>,
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> Option<ConstructSite> {
    let site = construct_sites.get(&start)?;
    let ResolvedCallTarget::ModuleExport {
        specifier,
        export_path,
        ..
    } = &site.target
    else {
        return None;
    };
    Some(ConstructSite {
        offset: start,
        specifier: specifier.to_string(),
        export_path: export_path.to_string(),
        target_file: resolve_spec(specifier),
    })
}

pub(super) fn project_local_aliases(flow: &ValueFlowFacts) -> (Vec<LocalAlias>, Vec<LocalAlias>) {
    let (mut local_aliases, mut written_aliases) = (Vec::new(), Vec::new());
    for binding in flow
        .bindings
        .iter()
        .filter(|b| super::project_types::keeps_value(b))
    {
        let target = project_arg_expr(&binding.value);
        if matches!(target, ArgExpr::Unknown) {
            continue;
        }
        let aliases = if binding.invalidated_at.is_none() {
            &mut local_aliases
        } else {
            &mut written_aliases
        };
        aliases.push(LocalAlias {
            scope: binding.scope,
            name: binding.name.clone(),
            target,
        });
    }
    (local_aliases, written_aliases)
}
