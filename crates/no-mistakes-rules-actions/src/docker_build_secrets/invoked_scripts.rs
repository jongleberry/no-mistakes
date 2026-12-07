use super::findings::unresolved;
use super::options::CompiledOptions;
use super::shell_build::check_script_into;
use super::ActionScriptRef;
use crate::workflow_script_paths::scripts::resolve_rel_path;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use std::collections::BTreeSet;

pub(super) fn is_posix_shell(shell: Option<&str>) -> bool {
    let Some(shell) = shell else {
        return true;
    };
    let head = shell
        .split_whitespace()
        .next()
        .unwrap_or("")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("");
    matches!(head, "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh")
}

pub(super) fn scan_invoked_tokens(
    tokens: &[String],
    workdir: Option<&str>,
    policy: Unanalyzable,
    options: &CompiledOptions,
    load_script: &dyn Fn(&str) -> ActionScriptRef,
    checked_scripts: &mut BTreeSet<String>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let base = match workdir {
        Some(dir) if dir.contains("${{") => return,
        Some(dir) => match resolve_rel_path(".", dir) {
            Some(path) => path,
            None => return,
        },
        None => String::new(),
    };
    for token in tokens {
        let Some(path) = resolve_rel_path(&base, token) else {
            continue;
        };
        if !checked_scripts.insert(path.clone()) {
            continue;
        }
        match load_script(&path) {
            ActionScriptRef::Found(src) => {
                let nested = check_script_into(&path, &src, 1, None, policy, options, diagnostics);
                let parent = path.rsplit_once('/').map(|(dir, _)| dir);
                scan_invoked_tokens(
                    &nested,
                    parent,
                    policy,
                    options,
                    load_script,
                    checked_scripts,
                    diagnostics,
                );
            }
            ActionScriptRef::Unreadable(error) => {
                diagnostics.unanalyzable(
                    policy,
                    unresolved(
                        &path,
                        1,
                        "unanalyzable",
                        &format!("cannot read script ({error})"),
                    ),
                );
            }
            ActionScriptRef::Missing => {}
        }
    }
}
