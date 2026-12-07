use super::{compile, CompiledOptions, Options};

fn compile_yaml(yaml: &str) -> anyhow::Result<CompiledOptions> {
    let raw: Options = serde_yaml::from_str(yaml)?;
    compile(raw)
}

#[test]
fn rejects_invalid_options_at_config_load() {
    for bad in [
        "scriptDirs: ['']",
        "scriptDirs: ['/abs/scripts']",
        "scriptDirs: ['scripts\\sub']",
        "scriptDirs: ['scripts/*']",
        "scriptDirs: ['../outside']",
        "scriptDirs: ['.']",
        "scriptDirs: ['scripts', './scripts/']",
        "include: ['']",
        "include: ['[invalid']",
        "events: ['workflow_dispatch']",
        "events: ['push', 'push']",
        "unknownKey: true",
    ] {
        assert!(compile_yaml(bad).is_err(), "expected error for `{bad}`");
    }
}

#[test]
fn normalizes_valid_script_dirs_and_events() {
    let compiled = compile_yaml("scriptDirs: ['./scripts/', 'tools/ci']\nevents: [pull_request]\n")
        .expect("valid options");
    assert_eq!(compiled.script_dirs, vec!["scripts", "tools/ci"]);
    assert_eq!(compiled.events, vec!["pull_request"]);
}
