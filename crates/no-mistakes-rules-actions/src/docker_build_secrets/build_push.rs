use super::action_step::StepEnv;
use super::env_bindings::EnvBindings;
use super::findings::{
    build_args_secret_message, build_args_variable_message, finding, unresolved,
};
use super::options::is_valid_env_name;
use super::secret_expr::evaluate_secret_value;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde_yaml::Value;

pub(super) fn inspect_build_push_step(
    env: &StepEnv<'_>,
    bindings: &EnvBindings,
    uses: &str,
    step: &serde_yaml::Mapping,
    step_id: Option<usize>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(with_val) = step
        .get(Value::String("with".to_owned()))
        .and_then(Value::as_mapping)
    else {
        return;
    };
    let Some(build_args) = with_val.get(Value::String("build-args".to_owned())) else {
        return;
    };
    let build_args_id = step_id
        .and_then(|id| env.document.field(id, "with"))
        .and_then(|id| env.document.field(id, "build-args"));
    let base_line = build_args_id.map_or(1, |id| env.document.resolved(id).line);
    match build_args {
        Value::String(text) => {
            for (offset, raw_line) in text.lines().enumerate() {
                let line = base_line + offset;
                inspect_build_arg_entry(env, bindings, uses, raw_line, line, diagnostics);
            }
        }
        Value::Sequence(items) => {
            let seq = build_args_id.and_then(|id| env.document.sequence(id));
            for (idx, item) in items.iter().enumerate() {
                let item_line = seq
                    .and_then(|nodes| nodes.get(idx))
                    .map_or(base_line, |id| env.document.resolved(*id).line);
                if let Some(entry) = item.as_str() {
                    inspect_build_arg_entry(env, bindings, uses, entry, item_line, diagnostics);
                } else {
                    diagnostics.unanalyzable(
                        env.policy,
                        unresolved(
                            env.rel,
                            item_line,
                            env.target,
                            "`build-args` entry is not a string",
                        ),
                    );
                }
            }
        }
        _ => diagnostics.unanalyzable(
            env.policy,
            unresolved(
                env.rel,
                base_line,
                env.target,
                "`build-args` must be a string or sequence",
            ),
        ),
    }
}

fn inspect_build_arg_entry(
    env: &StepEnv<'_>,
    bindings: &EnvBindings,
    uses: &str,
    raw_line: &str,
    line: usize,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return;
    }
    let (raw_name, _raw_val) = trimmed.split_once('=').unwrap_or((trimmed, ""));
    let candidate = raw_name.trim().trim_matches(['"', '\'']);
    let arg_name = if is_valid_env_name(candidate) {
        candidate
    } else {
        ""
    };
    let (hit, unclosed) = evaluate_secret_value(trimmed, arg_name, env.options);
    if unclosed {
        diagnostics.unanalyzable(
            env.policy,
            unresolved(
                env.rel,
                line,
                env.target,
                "unclosed `${{` expression in `build-args`",
            ),
        );
    }
    let msg = if let Some(secret_name) = hit {
        build_args_secret_message(env.rel, line, uses, arg_name, secret_name.as_deref())
    } else if let Some(name) = bindings.secret_reference(trimmed, env.options) {
        build_args_variable_message(env.rel, line, uses, arg_name, &name)
    } else {
        return;
    };
    diagnostics
        .findings
        .push(finding(env.rel, line, env.target, msg));
}
