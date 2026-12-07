use super::findings::{cli_build_arg_message, finding, unresolved};
use super::options::{is_valid_env_name, CompiledOptions};
use super::secret_expr::{evaluate_secret_value, mask_github_expressions};
use super::shell_args::{docker_build_args, invoked_script_token, skip_wrappers, unquote};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser};

pub fn check_shell_source(
    rel: &str,
    script: &str,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    if options.is_inactive() {
        return diagnostics;
    }
    check_script_into(rel, script, 1, None, policy, options, &mut diagnostics);
    diagnostics
}

pub(crate) fn check_script_into(
    rel: &str,
    script: &str,
    base_line: usize,
    fixed_target: Option<&str>,
    policy: Unanalyzable,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) -> Vec<String> {
    let Some(masked) = mask_github_expressions(script) else {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                base_line,
                fixed_target.unwrap_or("unanalyzable"),
                "unclosed `${{` expression in shell script",
            ),
        );
        return Vec::new();
    };
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let Some(tree) = parser.parse(&masked, None) else {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                base_line,
                fixed_target.unwrap_or("unanalyzable"),
                "failed to parse shell script",
            ),
        );
        return Vec::new();
    };
    let root = tree.root_node();
    if root.has_error() {
        let line = base_line + first_error_row(root).unwrap_or(0);
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                line,
                fixed_target.unwrap_or("unanalyzable"),
                "shell script contains a syntax error",
            ),
        );
        return Vec::new();
    }
    let mut invoked = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "command" {
            if let Some(script_ref) = inspect_command(
                rel,
                script,
                node,
                base_line,
                fixed_target,
                options,
                diagnostics,
            ) {
                invoked.push(script_ref);
            }
        }
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    invoked
}

fn inspect_command(
    rel: &str,
    script: &str,
    node: Node<'_>,
    base_line: usize,
    fixed_target: Option<&str>,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) -> Option<String> {
    let mut words = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if !matches!(child.kind(), "variable_assignment" | "file_redirect") {
            words.push((&script[child.byte_range()], child.start_position().row));
        }
    }
    let words = skip_wrappers(&words);
    let &(cmd, _) = words.first()?;
    let cmd_base = unquote(cmd).rsplit('/').next().unwrap_or(cmd);
    if cmd_base != "docker" {
        return invoked_script_token(words).map(str::to_owned);
    }
    let (subcommand, args) = docker_build_args(&words[1..])?;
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
            let eq_raw = raw.find("--build-arg=").map_or(after, |pos| {
                raw[pos + "--build-arg=".len()..].trim_matches(['"', '\''])
            });
            (eq_raw, 1)
        } else {
            index += 1;
            continue;
        };
        index += consumed;
        report_cli_build_arg(
            rel,
            base_line + row,
            fixed_target,
            subcommand,
            spec,
            options,
            diagnostics,
        );
    }
    None
}

fn report_cli_build_arg(
    rel: &str,
    line: usize,
    fixed_target: Option<&str>,
    subcommand: &str,
    spec: &str,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let cleaned = unquote(spec);
    let (raw_name, _) = cleaned.split_once('=').unwrap_or((cleaned, ""));
    let candidate = unquote(raw_name).trim();
    let arg_name = if is_valid_env_name(candidate) {
        candidate
    } else {
        ""
    };
    let (hit, _) = evaluate_secret_value(cleaned, arg_name, options);
    let Some(secret_name) = hit else {
        return;
    };
    let target = fixed_target.unwrap_or(if arg_name.is_empty() {
        "docker"
    } else {
        arg_name
    });
    let msg = cli_build_arg_message(rel, line, subcommand, arg_name, secret_name.as_deref());
    diagnostics.findings.push(finding(rel, line, target, msg));
}

fn first_error_row(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.has_error() {
            if let Some(row) = first_error_row(child) {
                return Some(row);
            }
        }
    }
    None
}
