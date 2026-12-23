//! The findings of each way to write a command, bare and with `requireWrapper`.

use super::{scan_script_with_env, EnvState, HitKind};
use crate::run_command_policy::options::tests::compile_yaml;
use serde::Deserialize;

const SAVED: &str = include_str!(
    "../../../../../test-cases/rules/github-actions-run-command-policy/command-forms.yml"
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    options: String,
    forms: Vec<Form>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    script: String,
    found: Vec<String>,
}

#[test]
fn each_form_gives_its_findings_with_and_without_a_wrapper() {
    let saved: Saved = serde_yaml::from_str(SAVED).expect("saved forms");
    let wrapped = format!("requireWrapper: {{ command: timeout }}\n{}", saved.options);
    for options in [&saved.options, &wrapped] {
        let compiled = compile_yaml(options);
        for form in &saved.forms {
            let mut found: Vec<String> =
                scan_script_with_env(&form.script, &compiled, &EnvState::default())
                    .into_iter()
                    .filter_map(|hit| match hit.kind {
                        HitKind::ForbiddenArg {
                            command, argument, ..
                        } => Some(format!("{command}: {argument}")),
                        // The wrapper's own findings and parse notes are not
                        // about these entries.
                        HitKind::Unwrapped { .. } => None,
                        HitKind::Unanalyzable { detail, .. }
                            if detail.contains("`requireWrapper`") =>
                        {
                            None
                        }
                        HitKind::Unanalyzable { .. } => Some("unanalyzable".to_string()),
                        HitKind::MissingRequired { command, .. } => {
                            Some(format!("{command}: missing"))
                        }
                        other => Some(format!("{other:?}")),
                    })
                    .collect();
            found.sort();
            assert_eq!(found, form.found, "{:?} with {options}", form.script);
        }
    }
}
