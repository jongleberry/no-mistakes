use super::run_from_args;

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
}
