#[test]
fn cli_entrypoint_selects_cli_parent_signal_policy() {
    let cli = include_str!("../../main/invocation.rs");

    assert!(cli.contains("ExecutionGuard::acquire_for_cli"));
}
