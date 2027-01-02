use super::{ArgFact, CallFact, ExprFact, FnId, Link, Path, PathBuf, RetryTarget, SymId};
pub(super) enum CallbackLookup {
    Found(Vec<(PathBuf, FnId)>),
    ForwardedParam,
    Unanalyzable,
}

pub(super) fn locate_callbacks(
    link: &Link<'_>,
    file: &Path,
    enclosing_fn: FnId,
    call: &CallFact,
    retry: &RetryTarget,
) -> CallbackLookup {
    if call
        .args
        .iter()
        .take(retry.callback_argument + 1)
        .any(|arg| matches!(arg, ArgFact::Spread(_)))
    {
        return CallbackLookup::Unanalyzable;
    }
    let Some(slot) = call.args.get(retry.callback_argument) else {
        return CallbackLookup::Unanalyzable;
    };
    let expr = match (&retry.callback_property, slot) {
        (None, ArgFact::Callback(id)) => {
            return CallbackLookup::Found(vec![(file.to_path_buf(), *id)])
        }
        (None, ArgFact::ConditionalCallbacks(cbs)) => {
            return CallbackLookup::Found(cbs.iter().map(|id| (file.to_path_buf(), *id)).collect());
        }
        (None, ArgFact::Expr(expr)) => expr,
        (Some(prop), ArgFact::Expr(ExprFact::Object(props))) => {
            let Some((_, value)) = props.iter().rev().find(|(key, _)| key == prop) else {
                return CallbackLookup::Unanalyzable;
            };
            value
        }
        _ => return CallbackLookup::Unanalyzable,
    };
    match expr {
        ExprFact::FnRef(fn_id) => CallbackLookup::Found(vec![(file.to_path_buf(), *fn_id)]),
        ExprFact::TargetRef(target) => link
            .resolve_fn(file, target)
            .map_or(CallbackLookup::Unanalyzable, |pair| {
                CallbackLookup::Found(vec![pair])
            }),
        ExprFact::Binding {
            symbol, prop: None, ..
        } => resolve_binding_callback(link, file, enclosing_fn, *symbol),
        _ => CallbackLookup::Unanalyzable,
    }
}

fn resolve_binding_callback(
    link: &Link<'_>,
    file: &Path,
    enclosing_fn: FnId,
    symbol: SymId,
) -> CallbackLookup {
    let Some(facts) = link.file(file) else {
        return CallbackLookup::Unanalyzable;
    };
    let mut cur = Some(enclosing_fn);
    while let Some(fn_id) = cur {
        let Some(func) = facts.functions.get(fn_id) else {
            break;
        };
        if let Some(super::super::facts::LocalBinding::Fn(target_fn)) = func.locals.get(&symbol) {
            return CallbackLookup::Found(vec![(file.to_path_buf(), *target_fn)]);
        }
        if func.params.iter().any(|p| p.symbol == symbol) {
            if let Some(name) = &func.name {
                let target = super::super::facts::Target::ModuleLocal {
                    name: name.clone(),
                    member_path: Vec::new(),
                };
                if func.parent == Some(0) && link.match_retry(file, &target).is_some() {
                    return CallbackLookup::ForwardedParam;
                }
            }
            return CallbackLookup::Unanalyzable;
        }
        cur = func.parent;
    }
    CallbackLookup::Unanalyzable
}
