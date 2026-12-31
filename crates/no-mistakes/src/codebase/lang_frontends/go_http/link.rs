use super::env::eval_receiver;

include!("link_types.rs");

pub(super) fn callee_target(
    func: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
) -> Option<(Option<String>, String)> {
    match func.kind() {
        "identifier" => {
            let name = source.get(func.byte_range())?;
            (!name.is_empty()).then(|| (None, name.to_owned()))
        }
        "selector_expression" => {
            let (op, field) = (
                func.child_by_field_name("operand")?,
                func.child_by_field_name("field")?,
            );
            let recv_state = eval_receiver(op, source, env);
            if op.kind() != "identifier"
                || recv_state.is_router()
                || matches!(recv_state, RouterState::Inline(_))
            {
                return None;
            }
            let (pkg, name) = (
                source.get(op.byte_range()).filter(|s| !s.is_empty())?,
                source.get(field.byte_range()).filter(|s| !s.is_empty())?,
            );
            Some((Some(pkg.to_owned()), name.to_owned()))
        }
        _ => None,
    }
}

pub(super) fn resolve_call_args(call: &GoHelperCall, slot: usize) -> Vec<RouterState> {
    let raw = if slot == super::env::RETURN_SLOT {
        call.mount_prefix
            .clone()
            .unwrap_or(RouterState::UnknownParameter)
    } else {
        super::env::argument(&call.arguments, slot)
    };
    raw.branches()
}

pub(super) fn record_call(
    func: Node<'_>,
    args: &[RouterState],
    is_callback: bool,
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut super::walk::WalkSink,
) -> Option<usize> {
    if args.is_empty() {
        return None;
    }
    let (callee_pkg, callee_name) = callee_target(func, source, env)?;
    // Even an entirely opaque argument list can target a typed router helper
    // in another file. Only a resolved helper can turn that into a warning.
    let arguments = if args.iter().all(|a| {
        matches!(
            a,
            RouterState::NotRouter | RouterState::Returned(_, super::env::ReturnedKind::External)
        )
    }) {
        Vec::new()
    } else {
        args.to_vec()
    };
    let idx = sink.calls.len();
    sink.calls.push(GoHelperCall {
        caller_helper: sink.caller.clone(),
        callee_pkg,
        receiver_type: None,
        callee_name,
        line,
        arguments,
        mount_prefix: None,
        is_callback,
    });
    Some(idx)
}

fn should_warn_unresolved_go(
    call: &GoHelperCall,
    caller_sum: &GoFileHttpSummary,
    facts: &crate::codebase::lang_frontends::facts::LangFactMap,
) -> bool {
    if let Some(alias) = &call.callee_pkg {
        if let Some(import_path) = caller_sum.imports.get(alias) {
            if !facts.files_by_module.contains_key(import_path) {
                return false;
            }
        }
    } else if matches!(
        call.callee_name.as_str(),
        "append"
            | "len"
            | "cap"
            | "make"
            | "new"
            | "delete"
            | "panic"
            | "recover"
            | "print"
            | "println"
            | "close"
            | "copy"
            | "complex"
            | "real"
            | "imag"
            | "clear"
            | "min"
            | "max"
    ) {
        return false;
    }
    call.mount_prefix.is_some()
        || call.is_callback
        || call
            .arguments
            .iter()
            .flat_map(RouterState::branches)
            .any(|arg| {
                arg.tainted_suffix().is_some()
                    || matches!(arg, RouterState::UnknownParameter)
                    || arg.prefix().is_some_and(|seg| !seg.is_empty())
            })
}

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "link_tests.rs"]
mod tests;
