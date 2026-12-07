use super::findings::{disallowed, inherit_disallowed, unresolved};
use super::visit::{visit, IfScope, WalkOutput};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;
use std::collections::BTreeSet;

pub(super) struct EmitCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) target: &'a str,
    pub(super) caller: Option<&'a str>,
    pub(super) allow: &'a BTreeSet<String>,
    pub(super) exemptions: &'a BTreeSet<String>,
    pub(super) policy: Unanalyzable,
}

pub(super) fn check_reusable_secrets(
    rel: &str,
    job_id: &str,
    job: &serde_yaml::Mapping,
    job_node: Option<usize>,
    document: &Document,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(secrets_value) = job.get(Value::String("secrets".to_owned())) else {
        return;
    };
    let line = job_node
        .and_then(|id| document.field_line(id, "secrets"))
        .unwrap_or(1);
    if secrets_value.as_str() == Some("inherit") {
        diagnostics
            .findings
            .push(inherit_disallowed(rel, line, job_id));
    } else if !secrets_value.is_mapping() {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                line,
                job_id,
                "reusable workflow secrets are not a static mapping",
            ),
        );
    }
}

pub(super) fn emit_walk_output(
    ctx: &EmitCtx<'_>,
    out: &WalkOutput,
    diagnostics: &mut AnalysisDiagnostics,
) {
    for &line in &out.merge_lines {
        diagnostics.unanalyzable(
            ctx.policy,
            unresolved(
                ctx.rel,
                line,
                ctx.target,
                "YAML merge `<<` may introduce secret references",
            ),
        );
    }
    for item in &out.refs {
        let Some(name) = &item.name else {
            diagnostics.unanalyzable(
                ctx.policy,
                unresolved(
                    ctx.rel,
                    item.line,
                    ctx.target,
                    "dynamic selector, whole `secrets` context, or unclosed expression",
                ),
            );
            continue;
        };
        emit_if_disallowed(ctx, item.line, name, diagnostics);
    }
}

fn emit_if_disallowed(
    ctx: &EmitCtx<'_>,
    line: usize,
    name: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let lower = name.to_ascii_lowercase();
    if !ctx.exemptions.contains(&lower) && !ctx.allow.contains(&lower) {
        diagnostics
            .findings
            .push(disallowed(ctx.rel, line, ctx.target, name, ctx.caller));
    }
}

pub(super) struct WorkflowEnv {
    entries: Vec<(Option<String>, WalkOutput)>,
}

pub(super) fn collect_workflow_env(
    root: &serde_yaml::Mapping,
    root_id: Option<usize>,
    document: &Document,
) -> Option<WorkflowEnv> {
    let env = root.get(Value::String("env".to_owned()))?;
    let env_node = root_id.and_then(|id| document.field(id, "env"));
    let Some(mapping) = env.as_mapping() else {
        let mut out = WalkOutput::default();
        visit(env, env_node, document, false, IfScope::Plain, &mut out);
        return Some(WorkflowEnv {
            entries: vec![(None, out)],
        });
    };
    let entries = mapping
        .iter()
        .map(|(k, v)| {
            let mut out = WalkOutput::default();
            if k.as_str() == Some("<<") {
                let line = env_node
                    .and_then(|id| document.field_line(id, "<<"))
                    .unwrap_or(1);
                out.merge_lines.push(line);
                return (None, out);
            }
            let key = k.as_str();
            let child = key.and_then(|name| env_node.and_then(|id| document.field(id, name)));
            visit(v, child, document, false, IfScope::Plain, &mut out);
            (key.map(str::to_owned), out)
        })
        .collect();
    Some(WorkflowEnv { entries })
}

pub(super) fn emit_inherited_workflow_env(
    ctx: &EmitCtx<'_>,
    workflow_env: &WorkflowEnv,
    job: &serde_yaml::Mapping,
    workflow_allow: Option<&BTreeSet<String>>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if job.contains_key(Value::String("uses".to_owned())) {
        return;
    }
    let overrides: BTreeSet<&str> = job
        .get(Value::String("env".to_owned()))
        .and_then(Value::as_mapping)
        .into_iter()
        .flat_map(|m| m.keys().filter_map(Value::as_str))
        .filter(|&k| k != "<<")
        .collect();
    for (var_name, env_out) in &workflow_env.entries {
        if var_name
            .as_deref()
            .is_some_and(|name| overrides.contains(name))
        {
            continue;
        }
        let Some(wf_allow) = workflow_allow else {
            emit_walk_output(ctx, env_out, diagnostics);
            continue;
        };
        for item in &env_out.refs {
            if let Some(name) = &item.name {
                if wf_allow.contains(&name.to_ascii_lowercase()) {
                    emit_if_disallowed(ctx, item.line, name, diagnostics);
                }
            }
        }
    }
}

pub(super) fn parse_yaml(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) -> Option<(Value, Document)> {
    let value: Value = match serde_yaml::from_str(source) {
        Ok(value) => value,
        Err(error) => {
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    error.location().map_or(1, |loc| loc.line()),
                    "unanalyzable",
                    &format!("invalid YAML ({error})"),
                ),
            );
            return None;
        }
    };
    let Some(document) = Document::parse_with_scalars(source) else {
        diagnostics.unanalyzable(policy, unresolved(rel, 1, "unanalyzable", "invalid YAML"));
        return None;
    };
    Some((value, document))
}
