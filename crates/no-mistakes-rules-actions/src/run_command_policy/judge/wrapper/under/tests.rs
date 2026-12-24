//! A command under the wrapper gives what the command pass gives without it.

use super::super::super::{scan_script_with_env, EnvState, Hit, HitKind};
use super::super::builtins::BUILTINS;
use super::is_diagnostic;
use crate::run_command_policy::options::tests::compile_yaml;
use crate::run_command_policy::options::CompiledOptions;
use serde::Deserialize;

/// `timeout`, and the wrappers the command pass reads through.
const WRAPPERS: [&str; 8] = [
    "timeout", "sudo", "env", "nohup", "time", "xargs", "command", "exec",
];

const SAVED: &str = include_str!(
    "../../../../../../../test-cases/rules/github-actions-run-command-policy/wrapper-parity.yml"
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    options: String,
    same: Vec<String>,
    started: Vec<String>,
    differs: Vec<Difference>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Difference {
    script: String,
    /// The wrappers this holds for; all of them when empty.
    #[serde(default)]
    wrappers: Vec<String>,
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
            HitKind::Unanalyzable { detail, .. } => {
                let name = |wrapper: &&str| format!("under `{wrapper}`");
                WRAPPERS
                    .iter()
                    .map(name)
                    .fold(detail.clone(), |text, name| {
                        text.replace(&name, "under the wrapper")
                    })
            }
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
fn compiled(wrapper: &str, options: &str) -> CompiledOptions {
    let entries: String = BUILTINS
        .iter()
        .map(|name| {
            format!("- {{ command: ['{name}'], forbidArgPatterns: [{{ pattern: boom }}] }}\n")
        })
        .collect();
    let required = format!("requireWrapper: {{ command: {wrapper} }}\n");
    compile_yaml(&format!("{required}{options}{entries}"))
}

/// `timeout` takes a duration before its command.
fn under(wrapper: &str, script: &str) -> String {
    let duration = if wrapper == "timeout" { " 5" } else { "" };
    format!("{wrapper}{duration} {script}")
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
fn a_wrapped_command_gives_what_the_same_command_gives_bare() {
    let saved: Saved = serde_yaml::from_str(SAVED).expect("saved comparison");
    for wrapper in WRAPPERS {
        let compiled = compiled(wrapper, &saved.options);
        let holds = |case: &&Difference| {
            case.wrappers.is_empty() || case.wrappers.iter().any(|name| name == wrapper)
        };
        let differs: Vec<&Difference> = saved.differs.iter().filter(holds).collect();
        let builtins = BUILTINS.iter().map(|name| format!("{name} boom"));
        let same = builtins
            .chain(saved.same.clone())
            .filter(|script| differs.iter().all(|case| case.script != *script))
            .map(|script| (format!("bash -c '{script}'"), Vec::new(), Vec::new()));
        let started = saved.started.iter();
        let started = started.map(|script| (script.clone(), Vec::new(), Vec::new()));
        let differs = differs.iter().map(|case| {
            let bare = format!("bash -c '{}'", case.script);
            (bare, case.only_wrapped.clone(), case.only_bare.clone())
        });
        for (bare, only_wrapped, only_bare) in same.chain(started).chain(differs) {
            let wrapped = under(wrapper, &bare);
            let (found, wrapped_found) = (hits(&bare, &compiled), hits(&wrapped, &compiled));
            assert_eq!(without(&wrapped_found, &found), only_wrapped, "{wrapped}");
            assert_eq!(without(&found, &wrapped_found), only_bare, "{wrapped}");
        }
    }
}

/// The wrapper is written inside text the command pass may not read, so the
/// entries are applied there, and only there.
#[test]
fn a_command_under_the_wrapper_is_reported_once_wherever_it_is_written() {
    for wrapper in WRAPPERS {
        let options = format!(
            "requireWrapper: {{ command: {wrapper} }}\ncommands:\n- {{ command: [tar], forbidArgPatterns: [{{ pattern: boom }}] }}\n"
        );
        let compiled = compile_yaml(&options);
        let command = under(wrapper, "tar boom");
        for script in [
            command.clone(),
            under(wrapper, "bash -c 'tar boom'"),
            under(wrapper, "bash -c \"bash -c 'tar boom'\""),
            format!("bash -c '{command}'"),
            format!("trap '{command}' EXIT"),
            format!("dash -c '{command}'"),
            format!("ksh -c '{command}'"),
            format!("bash -euo pipefail -c '{command}'"),
            format!("cat <<EOF\n$({command})\nEOF"),
            format!("trap \"bash -c '{command}'\" EXIT"),
            format!("dash -c \"bash -c '{command}'\""),
        ] {
            assert_eq!(hits(&script, &compiled), ["tar: forbidden"], "{script}");
        }
    }
}
