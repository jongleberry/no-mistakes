use super::env::eval_receiver;

include!("link_types.rs");

pub(super) fn record_call(
    func: Node<'_>,
    args: &[RouterState],
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut super::walk::WalkSink,
) {
    if args.is_empty() {
        return;
    }
    let (callee_pkg, callee_name) = match func.kind() {
        "identifier" => {
            let name = source.get(func.byte_range()).unwrap_or("");
            if name.is_empty() {
                return;
            }
            (None, name.to_owned())
        }
        "selector_expression" => {
            let (Some(op), Some(field)) = (
                func.child_by_field_name("operand"),
                func.child_by_field_name("field"),
            ) else {
                return;
            };
            if op.kind() != "identifier"
                || matches!(
                    eval_receiver(op, source, env),
                    RouterState::Prefix(_)
                        | RouterState::PartialGroup(_)
                        | RouterState::Parameter(..)
                        | RouterState::Inline(_)
                        | RouterState::Tainted
                )
            {
                return;
            }
            let (Some(pkg), Some(name)) = (
                source.get(op.byte_range()).filter(|s| !s.is_empty()),
                source.get(field.byte_range()).filter(|s| !s.is_empty()),
            ) else {
                return;
            };
            (Some(pkg.to_owned()), name.to_owned())
        }
        _ => return,
    };
    // Even an entirely opaque argument list can target a typed router helper
    // in another file. Only a resolved helper can turn that into a warning.
    let arguments = if args
        .iter()
        .all(|a| matches!(a, RouterState::NotRouter | RouterState::Returned(_)))
    {
        Vec::new()
    } else {
        args.to_vec()
    };
    sink.calls.push(GoHelperCall {
        caller_helper: sink.caller.clone(),
        callee_pkg,
        receiver_type: None,
        callee_name,
        line,
        arguments,
        mount_prefix: None,
    });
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
        || call.arguments.iter().any(|arg| {
            matches!(arg, RouterState::Tainted | RouterState::UnknownParameter)
                || arg.prefix().is_some_and(|seg| !seg.is_empty())
        })
}

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "link_tests.rs"]
mod tests;
