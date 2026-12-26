use super::findings::{cli_build_arg_message, cli_variable_message, finding};
use super::secret_expr::evaluate_secret_value;
use super::shell_args::{unquote, valid_build_arg_name};
use super::shell_build::ShellScanCtx;
use super::shell_walk::variables::{ForwardState, ShellVariables};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;

pub(super) fn scan_docker_build_args(
    ctx: &ShellScanCtx<'_>,
    subcommand: &str,
    args: &[(&str, usize)],
    nodes: &[Node<'_>],
    variables: &ShellVariables<'_, '_>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut index = 0;
    while index < args.len() {
        let (raw, row) = args[index];
        let unquoted = unquote(raw);
        if unquoted == "--" {
            break;
        }
        let (spec, value_at) = if unquoted == "--build-arg" {
            let Some((next_raw, _)) = args.get(index + 1) else {
                break;
            };
            (*next_raw, index + 1)
        } else if let Some(after) = unquoted.strip_prefix("--build-arg=") {
            let eq_raw = raw
                .split_once("--build-arg=")
                .map_or(after, |(_, rest)| rest);
            (eq_raw, index)
        } else {
            index += 1;
            continue;
        };
        index = value_at + 1;
        let line = ctx.base_line + row;
        report_cli_build_arg(
            ctx,
            line,
            subcommand,
            spec,
            nodes[value_at],
            variables,
            diagnostics,
        );
    }
}

fn report_cli_build_arg(
    ctx: &ShellScanCtx<'_>,
    line: usize,
    subcommand: &str,
    spec: &str,
    word: Node<'_>,
    variables: &ShellVariables<'_, '_>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let arg_name = valid_build_arg_name(spec);
    let bare = !spec.contains('=');
    if bare && !arg_name.is_empty() {
        match variables.forwards(&arg_name) {
            ForwardState::No => return,
            ForwardState::Uncertain => {
                let reason = format!(
                    "`{subcommand}` passes bare `--build-arg {arg_name}` after a dynamic `env` option that may unset it; pass an explicit non-secret value or unset literal names"
                );
                ctx.report_unresolved(line, &reason, diagnostics);
                return;
            }
            ForwardState::Yes => {}
        }
    }
    let (hit, _) = evaluate_secret_value(spec, &arg_name, ctx.options);
    let msg = if let Some(secret_name) = hit {
        cli_build_arg_message(ctx.rel, line, subcommand, &arg_name, secret_name.as_deref())
    } else if bare && !arg_name.is_empty() {
        let source = format!("${arg_name}");
        cli_variable_message(ctx.rel, line, subcommand, &arg_name, &source, &arg_name)
    } else if let Some(name) = variables.secret_in(word) {
        let source = format!("${name}");
        cli_variable_message(ctx.rel, line, subcommand, &arg_name, &source, &name)
    } else if let Some(name) = ctx.env.secret_reference(spec, ctx.options) {
        let source = format!("env.{name}");
        cli_variable_message(ctx.rel, line, subcommand, &arg_name, &source, &name)
    } else {
        return;
    };
    let target = ctx.fixed_target.unwrap_or(if arg_name.is_empty() {
        "docker"
    } else {
        &arg_name
    });
    diagnostics
        .findings
        .push(finding(ctx.rel, line, target, msg));
}
