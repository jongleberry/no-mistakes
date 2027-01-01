//! Key-write and dynamic/spread checks inside an active retry callback.

use super::env::Env;
use super::eval::eval_expr;
use super::flow::{Freshness, RetryContext};
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{FnFacts, KeyWriteKind};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

pub(super) fn check_key_writes(
    link: &Link<'_>,
    ctx: &RetryContext<'_>,
    file: &Path,
    func: &FnFacts,
    env: &Env,
    depth: usize,
    issues: &mut Vec<Issue>,
) {
    let mut active = FxHashSet::default();
    let report_file = ctx.retry_file.to_path_buf();
    for write in &func.key_writes {
        let mut value = || {
            let result = eval_expr(link, file, &write.value, env, depth, &mut active);
            if write.uncertain {
                result.uncertain("conditional write may retain an existing key")
            } else {
                result
            }
        };
        let report_line = if file == ctx.retry_file {
            write.line
        } else {
            ctx.retry_line
        };
        match &write.kind {
            KeyWriteKind::Field(name) if link.options.matches_field(name) => {
                emit_for_value(
                    value(),
                    ctx,
                    ("field", name, write.sink.as_deref(), file, write.line),
                    (&report_file, report_line),
                    issues,
                );
            }
            KeyWriteKind::Header(name) if link.options.matches_header(name) => {
                emit_for_value(
                    value(),
                    ctx,
                    ("header", name, write.sink.as_deref(), file, write.line),
                    (&report_file, report_line),
                    issues,
                );
            }
            KeyWriteKind::DynamicField | KeyWriteKind::DynamicHeader => {
                let header = matches!(write.kind, KeyWriteKind::DynamicHeader);
                if (header && link.options.key_headers_lower.is_empty())
                    || (!header && link.options.key_fields.is_empty())
                {
                    continue;
                }
                let val = value();
                if matches!(val, Freshness::Fresh { .. } | Freshness::Ambiguous { .. }) {
                    let sink_kind = if matches!(write.kind, KeyWriteKind::DynamicHeader) {
                        "header"
                    } else {
                        "field"
                    };
                    issues.push(Issue {
                        file: report_file.clone(),
                        line: report_line,
                        kind: IssueKind::UnanalyzableDynamicKey { sink_kind },
                    });
                }
            }
            KeyWriteKind::Spread(spread_expr) => {
                if let Freshness::Fresh { .. } =
                    eval_expr(link, file, spread_expr, env, depth, &mut active)
                {
                    issues.push(Issue {
                        file: report_file.clone(),
                        line: report_line,
                        kind: IssueKind::UnanalyzableSpread,
                    });
                } else if matches!(spread_expr, crate::no_fresh_idempotency_key_in_retry::facts::ExprFact::Call { args, .. } if args.iter().any(|a| matches!(eval_expr(link, file, a, env, depth, &mut active), Freshness::Fresh { .. })))
                {
                    issues.push(Issue {
                        file: report_file.clone(),
                        line: report_line,
                        kind: IssueKind::UnanalyzableSpread,
                    });
                }
            }
            _ => {}
        }
    }
}

fn emit_for_value(
    freshness: Freshness,
    ctx: &RetryContext<'_>,
    sink: (&'static str, &str, Option<&str>, &Path, usize),
    report: (&Path, usize),
    issues: &mut Vec<Issue>,
) {
    let (sink_kind, sink_name, sink_call, sink_file, sink_line) = sink;
    match freshness {
        Freshness::Fresh {
            producer_label,
            producer_file,
            producer_line,
        } => {
            issues.push(Issue {
                file: report.0.to_path_buf(),
                line: report.1,
                kind: IssueKind::FreshKeyInRetry {
                    producer_label,
                    producer_file,
                    producer_line,
                    sink_kind,
                    sink_name: sink_name.to_owned(),
                    sink_call: sink_call.map(str::to_owned),
                    sink_file: sink_file.to_path_buf(),
                    sink_line,
                    retry_label: ctx.retry_label.to_owned(),
                    retry_line: ctx.retry_line,
                },
            });
        }
        Freshness::Ambiguous { reason } => {
            issues.push(Issue {
                file: report.0.to_path_buf(),
                line: report.1,
                kind: IssueKind::UnanalyzableConditionalKey {
                    key_name: sink_name.to_owned(),
                    reason,
                },
            });
        }
        Freshness::Stable => {}
    }
}
