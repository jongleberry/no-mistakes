use super::{compile, CompiledOptions, Options};

pub(crate) fn compile_yaml(yaml: &str) -> CompiledOptions {
    let opts: Options = serde_yaml::from_str(yaml).expect("valid options yaml");
    compile(opts).expect("valid compiled options")
}

pub(crate) fn default_policy() -> CompiledOptions {
    compile_yaml(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/quoted-scalar/policy.yml"
    )))
}

#[test]
fn rejects_invalid_option_configurations() {
    for (yaml, needle) in [
        ("commands: [{ command: [] }]", "non-empty list"),
        (
            "commands: [{ command: ['gh api'], requireArgs: ['--method'] }]",
            "without whitespace",
        ),
        (
            "commands: [{ command: [gh], valueFlags: ['method'], requireArgs: ['--method'] }]",
            "valueFlags",
        ),
        (
            "commands: [{ command: [gh, api] }]",
            "at least one of requireArgs",
        ),
        (
            "commands: [{ command: [gh, api], forbidArgPatterns: [{ pattern: '[' }] }]",
            "invalid regex",
        ),
        (
            "commands: [{ command: [gh, api], requireArgs: [[]] }]",
            "non-empty argument strings",
        ),
        ("shellFiles: ['']", "options.shellFiles[0]"),
        ("shellFiles: ['[unclosed']", "options.shellFiles"),
        ("include: ['  ']", "options.include[0]"),
        (
            "commands: [{ command: [gh, api], unlessAnyArgs: [[]], requireArgs: ['-X'] }]",
            "unlessAnyArgs",
        ),
        (
            "commands: [{ command: [gh, api], forbidArgPatterns: [{ pattern: '' }] }]",
            "must be non-empty",
        ),
        (
            "commands: [{ command: [''], requireArgs: ['--x'] }]",
            "non-empty token",
        ),
        (
            "requireWrapper: { command: 'timeout 5' }",
            "options.requireWrapper.command",
        ),
        (
            "requireWrapper: { command: timeout, except: [[]] }",
            "options.requireWrapper.except[0] must be a non-empty list",
        ),
        (
            "requireWrapper: { command: timeout, except: [[./scripts/setup.sh]] }",
            "use the basename `setup.sh`",
        ),
        (
            "requireWrapper: { command: timeout, except: [[du], ['git status']] }",
            "options.requireWrapper.except[1][0]",
        ),
        (
            "requireWrapper: { command: timeout, maxPerStep: 0 }",
            "options.requireWrapper.maxPerStep must be at least 1",
        ),
    ] {
        let opts: Options = serde_yaml::from_str(yaml).expect("deserializes");
        let err = compile(opts).err().expect("expected compilation failure");
        assert!(
            format!("{err:#}").contains(needle),
            "expected `{needle}` in `{err:#}`"
        );
    }

    let valid: Options = serde_yaml::from_str(
        "commands: [{ command: [gh, api], requireArgs: [[foo, bar], [-c, x], [-c, y]] }]",
    )
    .unwrap();
    assert!(compile(valid).is_ok());
}

#[test]
fn require_wrapper_alone_is_a_check() {
    assert!(compile_yaml("requireWrapper: { command: timeout }").has_checks());
    assert!(!compile_yaml("{}").has_checks());
    for yaml in [
        "requireWrapper: {}",
        "requireWrapper: { command: timeout, exempt: [] }",
        "requireWrapper: { command: timeout, maxPerStep: -1 }",
        "requireWrapper: { command: timeout, maxPerStep: 1.5 }",
        "requireWrapper: { command: timeout, maxPerStep: '1' }",
        "requireWrapper: { command: timeout, max_per_step: 1 }",
    ] {
        assert!(serde_yaml::from_str::<Options>(yaml).is_err(), "{yaml}");
    }
}
