use super::composite::{check_local_action, CallSite, CompositeCtx};
use super::emit::{check_reusable_secrets, emit_walk_output, EmitCtx};
use super::findings::unresolved;
use super::scan::LocalAction;
use super::visit::{visit, IfScope, WalkOutput};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;
use std::collections::BTreeSet;

pub(super) struct JobScanCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) document: &'a Document,
    pub(super) allow: &'a BTreeSet<String>,
    pub(super) exemptions: &'a BTreeSet<String>,
    pub(super) policy: Unanalyzable,
    pub(super) load_action: &'a dyn Fn(&str) -> LocalAction,
}

pub(super) fn check_job(
    ctx: &JobScanCtx<'_>,
    job_id: &str,
    job_value: &Value,
    job_node: Option<usize>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let job_line = job_node
        .and_then(|id| ctx.document.node_line(id))
        .unwrap_or(1);
    let Some(job) = job_value.as_mapping() else {
        diagnostics.unanalyzable(
            ctx.policy,
            unresolved(ctx.rel, job_line, job_id, "job definition is not a mapping"),
        );
        return;
    };
    if job.get(Value::String("uses".to_owned())).is_some() {
        check_reusable_secrets(
            ctx.rel,
            job_id,
            job,
            job_node,
            ctx.document,
            ctx.policy,
            diagnostics,
        );
    }
    let mut out = WalkOutput::default();
    visit(
        job_value,
        job_node,
        ctx.document,
        false,
        IfScope::Job,
        &mut out,
    );
    let emit_ctx = EmitCtx {
        rel: ctx.rel,
        target: job_id,
        caller: None,
        allow: ctx.allow,
        exemptions: ctx.exemptions,
        policy: ctx.policy,
    };
    emit_walk_output(&emit_ctx, &out, diagnostics);
    let caller = format!("{}#{job_id}", ctx.rel);
    let comp_ctx = CompositeCtx {
        caller: &caller,
        target: job_id,
        allow: ctx.allow,
        exemptions: ctx.exemptions,
        policy: ctx.policy,
        load_action: ctx.load_action,
    };
    let mut visited = BTreeSet::new();
    for (uses, line) in out.step_uses {
        check_local_action(
            &comp_ctx,
            CallSite {
                file: ctx.rel,
                line,
                uses: &uses,
            },
            &mut visited,
            0,
            diagnostics,
        );
    }
}
