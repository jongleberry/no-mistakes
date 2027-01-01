//! Retry-site discovery and issue collection for `no-fresh-idempotency-key-in-retry`.

mod env;
mod eval;
mod flow;
mod keys;

use super::facts::{ArgFact, CallFact, ExprFact, FnId, SymId};
use super::link::Link;
use super::options::RetryTarget;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IssueKind {
    FreshKeyInRetry {
        producer_label: String,
        producer_file: PathBuf,
        producer_line: usize,
        sink_kind: &'static str,
        sink_name: String,
        sink_call: Option<String>,
        sink_file: PathBuf,
        sink_line: usize,
        retry_label: String,
        retry_line: usize,
    },
    UnanalyzableCallback {
        retry_label: String,
    },
    UnanalyzableConditionalKey {
        key_name: String,
        reason: String,
    },
    UnanalyzableDynamicKey {
        sink_kind: &'static str,
    },
    UnanalyzableSpread,
    UnanalyzableProducerEscape {
        producer_label: String,
    },
    UnanalyzableDepth,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Issue {
    pub(super) file: PathBuf,
    pub(super) line: usize,
    pub(super) kind: IssueKind,
}

pub(super) fn analyze_file(link: &Link<'_>, path: &Path) -> Vec<Issue> {
    let Some(facts) = link.file(path) else {
        return Vec::new();
    };
    let mut issues = Vec::new();
    for (fn_idx, func) in facts.functions.iter().enumerate() {
        for call in &func.calls {
            let Some(retry) = link.match_retry(path, &call.callee) else {
                continue;
            };
            analyze_retry_call(link, path, fn_idx, call, retry, &mut issues);
        }
    }
    issues.sort();
    issues.dedup();
    issues
}

fn analyze_retry_call(
    link: &Link<'_>,
    retry_file: &Path,
    enclosing_fn: FnId,
    call: &CallFact,
    retry: &RetryTarget,
    issues: &mut Vec<Issue>,
) {
    let retry_label = retry.export.clone();
    let callbacks = match locate_callbacks(link, retry_file, enclosing_fn, call, retry) {
        CallbackLookup::Found(cbs) => cbs,
        CallbackLookup::ForwardedParam => return,
        CallbackLookup::Unanalyzable => {
            issues.push(Issue {
                file: retry_file.to_path_buf(),
                line: call.line,
                kind: IssueKind::UnanalyzableCallback { retry_label },
            });
            return;
        }
    };
    for cb_file_fn in callbacks {
        let mut active = FxHashSet::default();
        let ctx = flow::RetryContext {
            retry_file,
            retry_line: call.line,
            retry_label: &retry_label,
        };
        flow::analyze_fn(
            link,
            &ctx,
            (&cb_file_fn.0, cb_file_fn.1),
            &Default::default(),
            0,
            &mut active,
            issues,
        );
    }
}

enum CallbackLookup {
    Found(Vec<(PathBuf, FnId)>),
    ForwardedParam,
    Unanalyzable,
}

fn locate_callbacks(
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
    let arg = match &retry.callback_property {
        None => slot,
        Some(prop) => match slot {
            ArgFact::Object(props) => match props.iter().rev().find(|(k, _)| k == prop) {
                Some((_, value)) => value,
                None => return CallbackLookup::Unanalyzable,
            },
            _ => return CallbackLookup::Unanalyzable,
        },
    };
    match arg {
        ArgFact::Callback(fn_id) | ArgFact::Expr(ExprFact::FnRef(fn_id)) => {
            CallbackLookup::Found(vec![(file.to_path_buf(), *fn_id)])
        }
        ArgFact::ConditionalCallbacks(cbs) => {
            CallbackLookup::Found(cbs.iter().map(|id| (file.to_path_buf(), *id)).collect())
        }
        ArgFact::Expr(ExprFact::TargetRef(target)) => link
            .resolve_fn(file, target)
            .map_or(CallbackLookup::Unanalyzable, |pair| {
                CallbackLookup::Found(vec![pair])
            }),
        ArgFact::Expr(ExprFact::Binding {
            symbol, prop: None, ..
        }) => resolve_binding_callback(link, file, enclosing_fn, *symbol),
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
        if let Some(super::facts::LocalBinding::Fn(target_fn)) = func.locals.get(&symbol) {
            return CallbackLookup::Found(vec![(file.to_path_buf(), *target_fn)]);
        }
        if func.params.contains(&Some(symbol)) {
            if let Some(name) = &func.name {
                let target = super::facts::Target::ModuleLocal {
                    name: name.clone(),
                    member_path: Vec::new(),
                };
                if link.match_retry(file, &target).is_some() {
                    return CallbackLookup::ForwardedParam;
                }
            }
            return CallbackLookup::Unanalyzable;
        }
        cur = func.parent;
    }
    CallbackLookup::Unanalyzable
}
