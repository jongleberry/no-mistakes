use super::run_from_args;
use std::path::PathBuf;

#[test]
fn run_from_args_handles_version_invalid_flags_and_commands() {
    assert_eq!(
        run_from_args(vec!["no-mistakes".into(), "--version".into()]),
        0
    );
    assert_eq!(
        run_from_args(vec!["no-mistakes".into(), "--not-a-real-flag".into()]),
        2
    );
    assert_eq!(run_from_args(vec!["no-mistakes".into(), "skill".into()]), 0);
    assert_ne!(
        run_from_args(vec![
            "no-mistakes".into(),
            "skill".into(),
            "nonexistent-skill-for-test".into(),
        ]),
        0
    );
    let invalid_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-config/invalid/fixture");
    assert_ne!(
        run_from_args(vec![
            "no-mistakes".into(),
            "check".into(),
            "--root".into(),
            invalid_root.to_str().unwrap().into(),
            "--json".into(),
        ]),
        0
    );
}

#[test]
fn with_cli_args_overrides_rerun_command_and_holder_args() {
    let args = vec![
        "no-mistakes".to_string(),
        "check".to_string(),
        "--root".to_string(),
        "demo".to_string(),
    ];
    no_mistakes_invocation::with_cli_args(&args, || {
        let current: Vec<String> = no_mistakes_invocation::current_cli_args()
            .into_iter()
            .map(|value| value.to_string_lossy().into_owned())
            .collect();
        assert_eq!(current, args);
        let findings: Vec<usize> = (1..=12).collect();
        let refs: Vec<&usize> = findings.iter().collect();
        let preview = crate::human_findings::locations_preview_with_inventory(
            &refs,
            |index| format!("src/f{index}.ts:{index}"),
            true,
        );
        assert!(
            preview.contains("no-mistakes check --root demo --format json"),
            "{preview}"
        );
        assert!(
            preview.contains("no-mistakes postgres lock-inventory --root demo"),
            "{preview}"
        );
    });
}
