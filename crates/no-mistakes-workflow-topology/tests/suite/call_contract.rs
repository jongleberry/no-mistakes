use no_mistakes_workflow_topology::ci_graph::permissions::{PermissionSource, ResolvedPermissions};
use no_mistakes_workflow_topology::workflow_topology::call_contract_diagnostics::diagnose_workflow_call_contracts;
use no_mistakes_workflow_topology::workflow_topology::model::{
    DiagnosticCode, JobKind, JsonScalar, WorkflowCallBindings, WorkflowCallContract,
    WorkflowCallEdge, WorkflowCallInput, WorkflowCallInputType, WorkflowCallOutput,
    WorkflowCallSecret, WorkflowCallSecretsBinding, WorkflowJobNode, WorkflowNode,
    WorkflowTopologyEdge,
};
use no_mistakes_workflow_topology::workflow_topology::parse::ParsedWorkflowOutputReference;
use std::collections::BTreeMap;

fn workflow_node(path: &str, callable: bool) -> WorkflowNode {
    WorkflowNode {
        id: path.into(),
        path: path.into(),
        name: path.into(),
        callable,
        workflow_call: None,
        triggers: Vec::new(),
        job_ids: Vec::new(),
        concurrency: None,
        env: None,
        secret_references: None,
    }
}

fn input(input_type: Option<WorkflowCallInputType>, required: bool) -> WorkflowCallInput {
    WorkflowCallInput {
        input_type,
        required,
        default: None,
        description: None,
    }
}

fn inherit_call(from: &str, target: &str, local: bool, to: Option<String>) -> WorkflowTopologyEdge {
    WorkflowTopologyEdge::Calls(WorkflowCallEdge {
        from: from.into(),
        target: target.into(),
        local,
        bindings: WorkflowCallBindings {
            inputs: BTreeMap::new(),
            secrets: WorkflowCallSecretsBinding::Inherit,
        },
        to,
    })
}

fn output_ref(job: &str, call_job_key: &str, output: &str) -> ParsedWorkflowOutputReference {
    ParsedWorkflowOutputReference {
        consumer_job_id: job.into(),
        call_job_key: call_job_key.into(),
        output: output.into(),
    }
}

#[test]
fn call_contract_diagnostics_cover_type_inherit_optional_and_output_duplicates() {
    let callee_path = ".github/workflows/callee.yml";
    let mut contract = WorkflowCallContract::default();
    contract.inputs.insert(
        "name".into(),
        input(Some(WorkflowCallInputType::String), true),
    );
    contract.inputs.insert(
        "flag".into(),
        input(Some(WorkflowCallInputType::Boolean), false),
    );
    contract.inputs.insert(
        "title".into(),
        input(Some(WorkflowCallInputType::String), true),
    );
    contract.inputs.insert(
        "count".into(),
        input(Some(WorkflowCallInputType::Number), true),
    );
    contract.inputs.insert(
        "opaque".into(),
        input(Some(WorkflowCallInputType::String), true),
    );
    contract.inputs.insert("any".into(), input(None, true));
    contract.secrets.insert(
        "token".into(),
        WorkflowCallSecret {
            required: true,
            description: None,
        },
    );
    contract.outputs.insert(
        "ready".into(),
        WorkflowCallOutput {
            value: Some("true".into()),
            description: None,
        },
    );
    let mut callee = workflow_node(callee_path, true);
    callee.workflow_call = Some(contract);
    let entry_workflow = workflow_node(".github/workflows/ci.yml", false);
    let remote = workflow_node(".github/workflows/remote.yml", true);
    let uncallable = workflow_node(".github/workflows/plain.yml", false);
    let remote_path = remote.path.clone();
    let uncallable_path = uncallable.path.clone();
    let call = WorkflowTopologyEdge::Calls(WorkflowCallEdge {
        from: ".github/workflows/ci.yml#build".into(),
        target: "./callee.yml".into(),
        local: true,
        bindings: WorkflowCallBindings {
            inputs: BTreeMap::from([
                (
                    "name".into(),
                    JsonScalar::Number(serde_json::Number::from(1)),
                ),
                ("title".into(), JsonScalar::Text("a".into())),
                ("Title".into(), JsonScalar::Text("b".into())),
                ("count".into(), JsonScalar::Bool(true)),
                ("opaque".into(), JsonScalar::Text("${{ inputs.x }}".into())),
                ("any".into(), JsonScalar::Bool(true)),
            ]),
            secrets: WorkflowCallSecretsBinding::Inherit,
        },
        to: Some(callee_path.into()),
    });
    let job = WorkflowJobNode {
        id: ".github/workflows/ci.yml#build".into(),
        workflow_id: ".github/workflows/ci.yml".into(),
        key: "build".into(),
        kind: JobKind::Job,
        name: None,
        condition: None,
        matrix: None,
        concurrency: None,
        steps: Vec::new(),
        environment: None,
        timeout_minutes: None,
        runs_on: None,
        permissions: ResolvedPermissions {
            source: PermissionSource::Default,
            scopes: BTreeMap::new(),
            assumed_default: true,
        },
        outputs: None,
        env: None,
        secret_references: None,
    };
    let mut diagnostics = Vec::new();
    diagnose_workflow_call_contracts(
        &[entry_workflow, callee, remote, uncallable],
        std::slice::from_ref(&job),
        &[
            call,
            inherit_call(
                ".github/workflows/ci.yml#remote",
                "org/repo/.github/workflows/reuse.yml@v1",
                false,
                Some(remote_path),
            ),
            inherit_call(
                ".github/workflows/ci.yml#plain",
                "./plain.yml",
                true,
                Some(uncallable_path),
            ),
        ],
        &[
            output_ref(".github/workflows/ci.yml#build", "build", "missing"),
            output_ref(".github/workflows/ci.yml#build", "build", "missing"),
            output_ref(".github/workflows/ci.yml#build", "build", "ready"),
            output_ref(".github/workflows/ci.yml#build", "other", "missing"),
        ],
        &mut diagnostics,
    );
    let codes: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    assert!(codes.contains(&DiagnosticCode::WorkflowCallInputTypeMismatch));
    assert!(codes.contains(&DiagnosticCode::UnknownWorkflowCallOutput));
    assert!(!codes.contains(&DiagnosticCode::MissingWorkflowCallSecret));
}

#[test]
fn workflow_input_literals_follow_runner_coercion() {
    let root = super::fixture("input-literals");
    let accepted =
        super::load_workflow_topology(&root, &Default::default(), &["accepted.yml".into()]);
    assert!(
        accepted.diagnostics.is_empty(),
        "{:?}",
        accepted.diagnostics
    );

    let topology = super::load_workflow_topology(&root, &Default::default(), &[]);
    let expected = [
        ("crossed", "count as boolean", "declares number"),
        ("crossed", "enabled as number", "declares boolean"),
        ("strings", "count as string", "declares number"),
        ("strings", "enabled as string", "declares boolean"),
        ("minor", "label as 3.10", r#"receives "3.1""#),
        ("upper", "label as TRUE", r#"receives "true""#),
        (
            "large",
            "label as 1234567890123456",
            r#"receives "1.23456789012346E+15""#,
        ),
    ];
    assert_eq!(
        topology.diagnostics.len(),
        expected.len(),
        "{:?}",
        topology.diagnostics
    );
    for (job, input, outcome) in expected {
        assert!(
            topology.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == DiagnosticCode::WorkflowCallInputTypeMismatch
                    && diagnostic
                        .message
                        .contains(&format!("#{job} provides input {input},"))
                    && diagnostic.message.contains(outcome)
            }),
            "{job}: {input} should report {outcome}"
        );
    }
}
