use super::*;
use no_mistakes_workflow_topology::workflow_topology::model::WorkflowCallSecret;

fn contract(name: &str) -> WorkflowCallContract {
    WorkflowCallContract {
        secrets: BTreeMap::from([(
            name.to_string(),
            WorkflowCallSecret {
                required: true,
                description: None,
            },
        )]),
        ..WorkflowCallContract::default()
    }
}

#[test]
fn inherited_secrets_preserve_wildcard_or_known_availability() {
    let inherit: Value = serde_yaml::from_str("secrets: inherit").unwrap();
    assert!(matches!(
        callee_secrets(
            &contract("token"),
            &inherit,
            &SecretState::direct(),
            &InputState::new(),
        ),
        Some(CalleeSecrets::Available(_))
    ));

    let explicit: Value =
        serde_yaml::from_str("secrets:\n  token: '${{ secrets.TOKEN }}'").unwrap();
    let Some(CalleeSecrets::Available(available)) = callee_secrets(
        &contract("token"),
        &explicit,
        &SecretState::direct(),
        &InputState::new(),
    ) else {
        panic!("expected explicit secret binding to satisfy required secret");
    };
    assert!(matches!(
        callee_secrets(&contract("token"), &inherit, &available, &InputState::new()),
        Some(CalleeSecrets::Available(_))
    ));
    assert!(matches!(
        callee_secrets(&contract("other"), &inherit, &available, &InputState::new()),
        Some(CalleeSecrets::UnavailableRequired(_))
    ));
}

#[test]
fn bindings_do_not_make_an_absent_parent_secret_available() {
    let absent = SecretState::reusable(BTreeMap::new(), false);
    let call: Value = serde_yaml::from_str("secrets: {token: '${{ secrets.token }}'}").unwrap();

    assert!(matches!(
        callee_secrets(&contract("token"), &call, &absent, &InputState::new()),
        Some(CalleeSecrets::UnavailableRequired(_))
    ));
}

#[test]
fn omitted_required_secret_binding_is_an_invalid_contract() {
    let omitted: Value = serde_yaml::from_str("{}").unwrap();

    assert!(callee_secrets(
        &contract("token"),
        &omitted,
        &SecretState::direct(),
        &InputState::new(),
    )
    .is_none());
}

#[test]
fn valid_secret_binding_contexts_supply_the_destination_secret() {
    for binding in [
        "${{ secrets['TOKEN'] }}",
        "${{ github.token }}",
        "${{ needs.setup.outputs.token }}",
        "${{ strategy.job-index }}",
        "${{ matrix.token }}",
        "${{ inputs.token }}",
        "${{ vars.TOKEN }}",
        "${{ secrets.MISSING || github.token }}",
    ] {
        let call_job: Value =
            serde_yaml::from_str(&format!("secrets:\n  token: \"{binding}\"")).unwrap();
        assert!(
            matches!(
                callee_secrets(
                    &contract("token"),
                    &call_job,
                    &SecretState::direct(),
                    &InputState::new(),
                ),
                Some(CalleeSecrets::Available(_))
            ),
            "{binding}"
        );
    }
}

#[test]
fn unavailable_secret_binding_contexts_do_not_supply_the_destination_secret() {
    for binding in [
        "${{ steps.setup.outputs.token }}",
        "${{ env.TOKEN }}",
        "${{ runner.os }}",
    ] {
        let call_job: Value =
            serde_yaml::from_str(&format!("secrets:\n  token: \"{binding}\"")).unwrap();
        assert!(
            callee_secrets(
                &contract("token"),
                &call_job,
                &SecretState::direct(),
                &InputState::new(),
            )
            .is_none(),
            "{binding}"
        );
    }
}
