use super::findings::{cli_build_arg_message, finding};
use super::secret_expr::evaluate_secret_value;
use super::shell_args::{unquote, valid_build_arg_name};
use super::shell_build::ShellScanCtx;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(super) fn scan_docker_build_args(
    ctx: &ShellScanCtx<'_>,
    subcommand: &str,
    args: &[(&str, usize)],
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut index = 0;
    while index < args.len() {
        let (raw, row) = args[index];
        let unquoted = unquote(raw);
        if unquoted == "--" {
            break;
        }
        let (spec, consumed) = if unquoted == "--build-arg" {
            let Some((next_raw, _)) = args.get(index + 1) else {
                break;
            };
            (*next_raw, 2)
        } else if let Some(after) = unquoted.strip_prefix("--build-arg=") {
            let eq_raw = raw
                .split_once("--build-arg=")
                .map_or(after, |(_, rest)| rest);
            (eq_raw, 1)
        } else {
            index += 1;
            continue;
        };
        index += consumed;
        report_cli_build_arg(ctx, ctx.base_line + row, subcommand, spec, diagnostics);
    }
}

fn report_cli_build_arg(
    ctx: &ShellScanCtx<'_>,
    line: usize,
    subcommand: &str,
    spec: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let arg_name = valid_build_arg_name(spec);
    let (hit, _) = evaluate_secret_value(spec, &arg_name, ctx.options);
    let Some(secret_name) = hit else {
        return;
    };
    let target = ctx.fixed_target.unwrap_or(if arg_name.is_empty() {
        "docker"
    } else {
        &arg_name
    });
    let msg = cli_build_arg_message(ctx.rel, line, subcommand, &arg_name, secret_name.as_deref());
    diagnostics
        .findings
        .push(finding(ctx.rel, line, target, msg));
}
