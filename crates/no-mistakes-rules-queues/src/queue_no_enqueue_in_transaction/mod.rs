//! Classify transaction APIs and callback receivers from prepared TypeScript facts.

use crate::call_graph::CallSiteView;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_ts_facts::path_norm::normalize_path;
use rayon::prelude::*;
use std::path::Path;

mod analyze;
mod analyze_callback;
pub mod builtins;
mod builtins_env;
mod callbacks;
mod callbacks_deferred;
pub mod host;
pub mod options;
mod receivers;
pub mod receivers_sets;
mod reexports;
mod scoped;
mod scoped_callbacks;
mod scoped_candidates;
mod scoped_escapes;
mod targets;
mod transactions;

pub use host::{TransactionApplication, TransactionFileFacts, TransactionRuleHost};
pub use options::RULE_ID;

use options::Api;

/// Check all configured `queue-no-enqueue-in-transaction` applications against `host`.
pub fn check<H: TransactionRuleHost>(
    root: &Path,
    applications: &[TransactionApplication<'_>],
    host: &H,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let root = normalize_path(root);
    for application in applications {
        let ctx = analyze::Context {
            root: &root,
            message_prefix: application.message_prefix,
            policy: application.policy,
            targets: &application.targets,
            host,
        };
        let per_file: Vec<AnalysisDiagnostics> = application
            .files
            .par_iter()
            .map(|file| {
                let mut local = AnalysisDiagnostics::default();
                let file = normalize_path(file);
                analyze::check_file(&ctx, &file, &mut local);
                local
            })
            .collect();
        for local in per_file {
            diagnostics.append(local);
        }
    }
    diagnostics.findings.sort();
    diagnostics.advisories.sort();
    diagnostics
}

fn finding<H: TransactionRuleHost>(
    ctx: &analyze::Context<'_, H>,
    site: &H::Site,
    api: Api<'_>,
) -> RuleFinding {
    let body = "Move this enqueue after the transaction commits. Return the job data from the callback and enqueue it after the transaction call resolves.";
    build_finding(ctx, site, body, format!("{}#{}", api.0, api.1))
}

fn scoped_finding<H: TransactionRuleHost>(
    ctx: &analyze::Context<'_, H>,
    site: &H::Site,
    api: Api<'_>,
) -> RuleFinding {
    build_finding(
        ctx,
        site,
        "Move this enqueue after the transaction commits. Await the handle's commit before publishing.",
        format!("{}#{}", api.0, api.1),
    )
}

fn unanalyzable<H: TransactionRuleHost>(
    ctx: &analyze::Context<'_, H>,
    site: &H::Site,
    reason: &str,
) -> RuleFinding {
    build_finding(ctx, site, reason, "unanalyzable".into())
}

fn build_finding<H: TransactionRuleHost>(
    ctx: &analyze::Context<'_, H>,
    site: &H::Site,
    body: &str,
    target: String,
) -> RuleFinding {
    finding_at(
        ctx,
        site.file(),
        site.line(),
        Some(site.source_callee().to_owned()),
        body,
        target,
    )
}

fn finding_at<H: TransactionRuleHost>(
    ctx: &analyze::Context<'_, H>,
    file: &Path,
    line: u32,
    import: Option<String>,
    body: &str,
    target: String,
) -> RuleFinding {
    let message = with_message(ctx.message_prefix, body.to_owned());
    RuleFinding {
        rule: RULE_ID.into(),
        file: relative_slash_path(ctx.root, file),
        line: line as usize,
        message,
        import,
        target: Some(target),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod check_tests;
