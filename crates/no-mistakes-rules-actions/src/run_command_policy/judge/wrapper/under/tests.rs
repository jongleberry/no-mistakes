//! A command under the wrapper gives what the command pass gives without it.

use super::super::super::{scan_script_with_env, EnvState, Hit, HitKind};
use super::super::resolve::BUILTINS;
use super::is_diagnostic;
use crate::run_command_policy::options::tests::compile_yaml;
use crate::run_command_policy::options::CompiledOptions;
use serde::Deserialize;

const SAVED: &str = include_str!(
    "../../../../../../../test-cases/rules/github-actions-run-command-policy/wrapper-parity.yml"
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    options: String,
    same: Vec<String>,
    differs: Vec<Difference>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Difference {
    script: String,
    /// What only the wrapped form reports.
    only_wrapped: Vec<String>,
    #[serde(default)]
    only_bare: Vec<String>,
}

/// Every hit that is not about the wrapper itself, as one line each.
fn hits(script: &str, compiled: &CompiledOptions) -> Vec<String> {
    let mut hits: Vec<String> = scan_script_with_env(script, compiled, &EnvState::default())
        .iter()
        .filter(|hit| !about_the_wrapper(hit))
        .map(|hit| match &hit.kind {
            HitKind::MissingRequired { command, .. } => format!("{command}: required"),
            HitKind::MissingEnv { command, name, .. } => format!("{command}: env {name}"),
            HitKind::ForbiddenArg { command, .. } => format!("{command}: forbidden"),
            HitKind::Unanalyzable { detail, .. } => detail.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    // Not deduplicated: one command must give each finding once.
    hits.sort();
    hits
}

fn about_the_wrapper(hit: &Hit) -> bool {
    match &hit.kind {
        HitKind::Unanalyzable { detail, .. } => detail.contains("`requireWrapper`"),
        _ => !is_diagnostic(hit) && matches!(hit.kind, HitKind::Unwrapped { .. }),
    }
}

/// `options` plus one entry for each builtin, each forbidding `boom`.
fn compiled(options: &str) -> CompiledOptions {
    let entries: String = BUILTINS
        .iter()
        .map(|name| {
            format!("- {{ command: ['{name}'], forbidArgPatterns: [{{ pattern: boom }}] }}\n")
        })
        .collect();
    compile_yaml(&format!("{options}{entries}"))
}

fn forms(script: &str, compiled: &CompiledOptions) -> (Vec<String>, Vec<String>) {
    let bare = format!("bash -c '{script}'");
    let wrapped = format!("timeout 5 {bare}");
    (hits(&bare, compiled), hits(&wrapped, compiled))
}

/// `left` without what `right` also holds, counting repeats.
fn without(left: &[String], right: &[String]) -> Vec<String> {
    let mut left = left.to_vec();
    for item in right {
        if let Some(at) = left.iter().position(|held| held == item) {
            left.remove(at);
        }
    }
    left
}

#[test]
fn a_wrapped_shell_gives_what_the_same_shell_gives_bare() {
    let saved: Saved = serde_yaml::from_str(SAVED).expect("saved comparison");
    let compiled = compiled(&saved.options);
    let builtins = BUILTINS.iter().map(|name| format!("{name} boom"));
    for script in builtins.chain(saved.same) {
        let (bare, wrapped) = forms(&script, &compiled);
        assert_eq!(wrapped, bare, "{script}");
    }
    for case in saved.differs {
        let (bare, wrapped) = forms(&case.script, &compiled);
        assert_eq!(
            without(&wrapped, &bare),
            case.only_wrapped,
            "{}",
            case.script
        );
        assert_eq!(without(&bare, &wrapped), case.only_bare, "{}", case.script);
    }
}

#[test]
fn a_wrapper_the_command_pass_reads_through_reports_once() {
    for wrapper in ["sudo", "env", "nohup", "time", "xargs", "command", "exec"] {
        let compiled = compile_yaml(&format!(
            "requireWrapper: {{ command: {wrapper} }}\ncommands:\n- {{ command: [tar], forbidArgPatterns: [{{ pattern: boom }}] }}\n"
        ));
        for script in [
            "tar boom",
            "bash -c 'tar boom'",
            "bash -c \"bash -c 'tar boom'\"",
        ] {
            let found = hits(&format!("{wrapper} {script}"), &compiled);
            assert_eq!(found, ["tar: forbidden"], "{wrapper} {script}");
        }
    }
}
