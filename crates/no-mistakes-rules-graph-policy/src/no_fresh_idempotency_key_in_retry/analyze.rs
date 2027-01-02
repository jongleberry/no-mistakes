//! Retry-site discovery and issue collection for `no-fresh-idempotency-key-in-retry`.

mod arguments;
mod call_eval;
mod callbacks;
mod env;
mod eval;
mod flow;
mod keys;
mod params;
mod projection;
mod updates;

use super::facts::{ArgFact, CallFact, ExprFact, FnId, SymId};
use super::link::Link;
use super::options::RetryTarget;
use callbacks::{locate_callbacks, CallbackLookup};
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
    UnanalyzableExport(String),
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
                if let Some(name) = link.uncertain_retry(path, &call.callee) {
                    issues.push(Issue {
                        file: path.to_owned(),
                        line: call.line,
                        kind: IssueKind::UnanalyzableExport(name),
                    });
                }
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
            conditional: false,
            retry_file,
            retry_line: call.line,
            retry_label: &retry_label,
        };
        flow::analyze_fn(
            link,
            Some(&ctx),
            (&cb_file_fn.0, cb_file_fn.1),
            Default::default(),
            0,
            &mut active,
            issues,
        );
    }
}
