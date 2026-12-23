use super::external::is_direct_external_call;
use super::model::{
    ArgExpr, CallSite, CallableKey, FileId, FileProjection, PoolId, ProjectProjection,
};
use super::options::CompiledOptions;
use super::pools::{ExprResolution, PoolResolver};
use super::{RULE_ID, TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) use super::local_sites_guards::guard_suppresses;

pub(super) const MSG_DIRECT_POOL: &str = "This call uses the pool while a client from that pool is still checked out. Use the checked-out client, or release it first.";
pub(super) const MSG_DIRECT_EXTERNAL: &str = "This awaited call runs while a pooled client is checked out. Move it outside the transaction or release the client first.";
pub(super) const MSG_SAME_FILE_POOL: &str = "This helper queries or connects on the held pool while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";
pub(super) const MSG_SAME_FILE_EXTERNAL: &str = "This helper performs an external call while a pooled client is checked out. Move the external call outside the transaction or release the client first.";

pub(super) fn direct_hit(
    project: &ProjectProjection,
    options: &CompiledOptions,
    pools: &PoolResolver<'_>,
    file_id: FileId,
    site: &CallSite,
    held_pools: &[PoolId],
    joined: bool,
) -> Option<(&'static str, &'static str)> {
    if direct_pool(pools, file_id, site, held_pools) {
        return Some((TARGET_HELD_POOL_QUERY, MSG_DIRECT_POOL));
    }
    if joined && is_direct_external_call(project, options, file_id, site) {
        return Some((TARGET_EXTERNAL_CALL, MSG_DIRECT_EXTERNAL));
    }
    None
}

fn direct_pool(
    pools: &PoolResolver<'_>,
    file_id: FileId,
    site: &CallSite,
    held_pools: &[PoolId],
) -> bool {
    let ArgExpr::Member(receiver, prop) = &site.callee_expr else {
        return false;
    };
    if !pools.options.pool_method(prop) {
        return false;
    }
    let ExprResolution::Pool(pool_id) = pools.resolve_expr(file_id, site.caller_id, receiver)
    else {
        return false;
    };
    held_pools.contains(&pool_id)
}

pub(super) fn make_finding(
    file_path: &str,
    site: &CallSite,
    target: &str,
    body: &str,
    custom_message: Option<&str>,
) -> RuleFinding {
    let message =
        custom_message.map_or_else(|| body.to_owned(), |prefix| format!("{prefix}: {body}"));
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file_path.to_owned(),
        line: site.line as usize,
        message,
        import: Some(site.source_callee.clone()),
        target: Some(target.to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

fn argument<'a>(pools: &PoolResolver<'a>, file: FileId, arg: &'a ArgExpr) -> &'a ArgExpr {
    if let ArgExpr::Local { scope, name } = arg {
        return pools
            .aliases
            .get(&(file, *scope, name.as_str()))
            .copied()
            .unwrap_or(arg);
    }
    arg
}

pub(super) fn joins_result(file: &FileProjection, site: &CallSite) -> bool {
    site.awaited || site.caller_id
        .and_then(|id| file.callable_returns.get(&id))
        .is_some_and(|returns| returns.iter().any(|value| matches!(value, super::model::ReturnExpr::Expr(ArgExpr::Call(offset)) if *offset == site.offset)))
}

#[derive(Clone, Copy)]
pub(super) struct CallbackRun<'a> {
    pub(super) target: CallableKey,
    /// The callback runs to its end, not only to its first suspension.
    pub(super) joined: bool,
    /// The call that starts a mapper. A promise continuation has none.
    pub(super) mapper: Option<&'a CallSite>,
}

/// A callback runs either to its first suspension or through a promise join.
pub(super) fn callback_run<'a>(
    pools: &'a PoolResolver<'_>,
    file: FileId,
    site: &'a CallSite,
    joined: bool,
) -> Option<CallbackRun<'a>> {
    let ArgExpr::Member(receiver, method) = &site.callee_expr else {
        return None;
    };
    let receiver = argument(pools, file, receiver);
    let (callback, joined, mapper) = match (receiver, method.as_str()) {
        (ArgExpr::Local { scope: 0, name }, "from") if name == "Array" => {
            (site.arguments.get(1), false, Some(site))
        }
        (ArgExpr::Local { scope: 0, name }, "all" | "allSettled" | "race" | "any")
            if joined && name == "Promise" =>
        {
            let ArgExpr::Call(offset) = argument(pools, file, site.arguments.first()?) else {
                return None;
            };
            let mapper = *pools.chains_by_offset.get(&(file, *offset))?;
            let callback = match &mapper.callee_expr {
                ArgExpr::Member(_, method) if method == "map" => mapper.arguments.first(),
                ArgExpr::Member(receiver, method)
                    if method == "from"
                        && matches!(receiver.as_ref(), ArgExpr::Local { scope: 0, name } if name == "Array") =>
                {
                    mapper.arguments.get(1)
                }
                _ => None,
            };
            (
                callback,
                matches!(method.as_str(), "all" | "allSettled"),
                Some(mapper),
            )
        }
        (_, "then" | "catch" | "finally") if joined => (site.arguments.first(), true, None),
        (
            ArgExpr::Array,
            "map" | "flatMap" | "forEach" | "filter" | "find" | "findIndex" | "findLast"
            | "findLastIndex" | "some" | "every" | "reduce" | "reduceRight" | "sort" | "toSorted",
        ) => (site.arguments.first(), false, Some(site)),
        _ => return None,
    };
    let target = match argument(pools, file, callback?) {
        ArgExpr::Callable(id) => CallableKey {
            file,
            callable_id: *id,
        },
        ArgExpr::Local { scope: 0, name } => {
            use super::helpers::{resolve_module_callable, ResolvedExportTarget};
            let ResolvedExportTarget::Callable(target) =
                resolve_module_callable(pools.project, file, name, &mut Default::default())?
            else {
                return None;
            };
            target
        }
        ArgExpr::Local { scope, name } => CallableKey {
            file,
            callable_id: *pools
                .project
                .file(file)
                .scoped_callables
                .get(scope)?
                .get(name.as_str())?,
        },
        _ => return None,
    };
    // A declaration no longer proves the callback identity after a write.
    // Calling a generator only creates an iterator, even before its first await.
    let owner = pools.project.file(target.file);
    if owner.reassigned.contains(&target.callable_id)
        || owner.generator_callables.contains(&target.callable_id)
    {
        return None;
    }
    Some(CallbackRun {
        target,
        joined,
        mapper,
    })
}
