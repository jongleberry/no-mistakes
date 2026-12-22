pub(super) use super::check_parsed;
pub(super) use crate::run_command_policy::judge::tests::scan_script;
pub(super) use crate::run_command_policy::options::tests::compile_yaml;
pub(super) use crate::run_command_policy::options::CompiledOptions;
pub(super) use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

pub(super) fn gh_api_policy() -> CompiledOptions {
    compile_yaml(
        r#"
commands:
  - command: [gh, api]
    valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
    whenAnyArgs: [-f, -F, --field, --raw-field]
    unlessAnyArgs: [graphql]
    requireAnyArgs: [--method, -X]
    message: "Specify --method or -X with field flags."
  - command: [gh, api]
    valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
    forbidArgPatterns:
      - pattern: '[?]'
        scope: positional
    message: "Avoid query strings in gh api endpoints."
"#,
    )
}

pub(super) fn env_policy() -> CompiledOptions {
    compile_yaml(
        r#"
commands:
  - command: [tool, run]
    requireEnv: [API_TOKEN, DEPLOY_TARGET]
"#,
    )
}

pub(super) fn env_check(yaml: &str) -> (usize, usize) {
    let value = serde_yaml::from_str(yaml).unwrap();
    let out = check_parsed(
        ".github/workflows/env.yml",
        yaml,
        false,
        &value,
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    (out.findings.len(), out.advisories.len())
}

pub(super) fn env_workflow(extra_scopes: &str, script: &str) -> String {
    format!(
        "on: push\n{extra_scopes}jobs:\n  build:\n    steps:\n      - run: |\n          {script}\n"
    )
}
