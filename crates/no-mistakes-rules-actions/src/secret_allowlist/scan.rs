use super::emit::{emit_inherited_workflow_env, emit_walk_output, parse_yaml, EmitCtx};
use super::findings::unresolved;
use super::job::{check_job, JobScanCtx};
use super::options::CompiledOptions;
use super::visit::{visit, IfScope, WalkOutput};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;

pub enum LocalAction {
    Found { rel: String, source: String },
    Unreadable { rel: String, error: String },
    Unresolved { error: String },
    Missing,
}

pub fn check_source(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    options: &CompiledOptions,
    load_action: &dyn Fn(&str) -> LocalAction,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    if !options.governs_workflow(rel) {
        return diagnostics;
    }
    let Some((value, document)) = parse_yaml(rel, source, policy, &mut diagnostics) else {
        return diagnostics;
    };
    let Some(root) = value.as_mapping() else {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "workflow is not a mapping"),
        );
        return diagnostics;
    };
    let root_id = document.roots().first().copied();
    let wf_allow = options.for_workflow(rel);
    if let Some(allow) = wf_allow {
        let ctx = EmitCtx {
            rel,
            target: "workflow",
            caller: None,
            allow,
            exemptions: &options.exemptions,
            policy,
        };
        check_workflow_root(root, root_id, &document, &ctx, &mut diagnostics);
    } else if root.contains_key(key("<<")) {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "workflow merge may supply jobs"),
        );
    }
    let Some(jobs_value) = root.get(key("jobs")) else {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "workflow has no jobs to analyze"),
        );
        return diagnostics;
    };
    let jobs_node = root_id.and_then(|id| document.field(id, "jobs"));
    let Some(jobs) = jobs_value.as_mapping() else {
        let line = jobs_node.and_then(|id| document.node_line(id)).unwrap_or(1);
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, line, "unanalyzable", "jobs is not a mapping"),
        );
        return diagnostics;
    };
    let workflow_env = collect_workflow_env(root, root_id, &document);
    for (job_key, job_value) in jobs {
        if job_key.as_str() == Some("<<") {
            let line = jobs_node
                .and_then(|id| document.field_line(id, "<<"))
                .unwrap_or(1);
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    line,
                    "unanalyzable",
                    "jobs merge may supply additional jobs",
                ),
            );
            continue;
        }
        let Some(job_id) = job_key.as_str() else {
            let line = jobs_node.and_then(|id| document.node_line(id)).unwrap_or(1);
            diagnostics.unanalyzable(
                policy,
                unresolved(rel, line, "unanalyzable", "job name is not a string"),
            );
            continue;
        };
        let Some(allow) = options.for_job(rel, job_id) else {
            continue;
        };
        if let Some(env_out) = &workflow_env {
            let env_ctx = EmitCtx {
                rel,
                target: job_id,
                caller: None,
                allow,
                exemptions: &options.exemptions,
                policy,
            };
            emit_inherited_workflow_env(&env_ctx, env_out, wf_allow, &mut diagnostics);
        }
        let job_node = jobs_node.and_then(|id| document.field(id, job_id));
        let ctx = JobScanCtx {
            rel,
            document: &document,
            allow,
            exemptions: &options.exemptions,
            policy,
            load_action,
        };
        check_job(&ctx, job_id, job_value, job_node, &mut diagnostics);
    }
    diagnostics
}

fn check_workflow_root(
    root: &serde_yaml::Mapping,
    root_id: Option<usize>,
    document: &Document,
    ctx: &EmitCtx<'_>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut out = WalkOutput::default();
    for (k, v) in root {
        let Some(name) = k.as_str() else {
            diagnostics.unanalyzable(
                ctx.policy,
                unresolved(ctx.rel, 1, "unanalyzable", "workflow keys must be strings"),
            );
            continue;
        };
        if matches!(name, "on" | "jobs") {
            continue;
        }
        if name == "<<" {
            let line = root_id
                .and_then(|id| document.field_line(id, "<<"))
                .unwrap_or(1);
            out.merge_lines.push(line);
            continue;
        }
        let child = root_id.and_then(|id| document.field(id, name));
        visit(v, child, document, false, IfScope::Plain, &mut out);
    }
    emit_walk_output(ctx, &out, diagnostics);
}

fn collect_workflow_env(
    root: &serde_yaml::Mapping,
    root_id: Option<usize>,
    document: &Document,
) -> Option<WalkOutput> {
    let env = root.get(key("env"))?;
    let env_node = root_id.and_then(|id| document.field(id, "env"));
    let mut out = WalkOutput::default();
    visit(env, env_node, document, false, IfScope::Plain, &mut out);
    Some(out)
}

fn key(name: &str) -> Value {
    Value::String(name.to_owned())
}
