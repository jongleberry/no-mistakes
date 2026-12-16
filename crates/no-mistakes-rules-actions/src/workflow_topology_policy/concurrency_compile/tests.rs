use super::{self as concurrency_compile, CompiledIntent};
use anyhow::Result;
use std::collections::BTreeMap;

pub(in super::super) fn options(yaml: &str) -> super::super::Options {
    serde_yaml::from_str(yaml).unwrap()
}

fn compile(yaml: &str) -> Result<BTreeMap<String, CompiledIntent>> {
    concurrency_compile::compile(&options(yaml).concurrency_policy)
}

fn error(yaml: &str) -> String {
    compile(yaml).unwrap_err().to_string()
}

#[test]
fn missing_pending_cancellation_and_scope_are_config_errors() {
    let pending = error(
        r#"
concurrencyPolicy:
  ci.yml:
    cancellation: retain-running
    scope: [run]
"#,
    );
    assert!(
        pending.contains("workflow-topology-policy option concurrencyPolicy: missing pending"),
        "{pending}"
    );
    let cancellation = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    scope: [run]
"#,
    );
    assert!(
        cancellation.contains("missing cancellation"),
        "{cancellation}"
    );
    let scope = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: retain-running
"#,
    );
    assert!(scope.contains("missing scope"), "{scope}");
}

#[test]
fn unknown_pending_cancellation_and_scope_are_config_errors() {
    let pending = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: soon
    cancellation: retain-running
    scope: [run]
"#,
    );
    assert!(pending.contains("unknown pending: soon"), "{pending}");
    let cancellation = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: maybe
    scope: [run]
"#,
    );
    assert!(
        cancellation.contains("unknown cancellation: maybe"),
        "{cancellation}"
    );
    let scope = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: retain-running
    scope: [branch]
"#,
    );
    assert!(scope.contains("unknown scope: branch"), "{scope}");
}

#[test]
fn duplicate_empty_and_combined_fixed_resource_scopes_are_config_errors() {
    let duplicate = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: retain-running
    scope: [sha, sha]
"#,
    );
    assert!(duplicate.contains("duplicate scope: sha"), "{duplicate}");
    let empty = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: retain-running
    scope: []
"#,
    );
    assert!(empty.contains("empty scope"), "{empty}");
    let combined = error(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: fifo
    cancellation: retain-running
    scope: [fixed-resource, sha]
"#,
    );
    assert!(
        combined.contains("fixed-resource combined with another scope"),
        "{combined}"
    );
}

#[test]
fn valid_policy_normalizes_scope_order_and_fixed_resource() {
    let compiled = compile(
        r#"
concurrencyPolicy:
  ci.yml:
    pending: coalesce-latest
    cancellation: conditional
    scope: [sha, pull-request]
  deploy.yml:
    pending: fifo
    cancellation: retain-running
    scope: [fixed-resource]
"#,
    )
    .unwrap();
    assert_eq!(compiled["ci.yml"].pending, "coalesce-latest");
    assert_eq!(compiled["ci.yml"].cancellation, "conditional");
    assert_eq!(
        compiled["ci.yml"].scope,
        vec!["pull-request".to_string(), "sha".to_string()]
    );
    assert_eq!(compiled["deploy.yml"].pending, "fifo");
    assert!(compiled["deploy.yml"].scope.is_empty());
}

pub(in super::super) mod support {
    use no_mistakes_workflow_topology::ci_graph::permissions::{
        PermissionSource, ResolvedPermissions,
    };
    use no_mistakes_workflow_topology::workflow_topology::model::{
        ConcurrencyEffective, ConcurrencyRaw, ConcurrencyValue, JobKind, WorkflowConcurrency,
        WorkflowJobNode, WorkflowNode, WorkflowTopology,
    };
    use std::collections::BTreeMap;

    pub(in crate::workflow_topology_policy) fn concurrency(
        group: &str,
        cancel: ConcurrencyValue,
        queue: &str,
    ) -> WorkflowConcurrency {
        WorkflowConcurrency {
            raw: ConcurrencyRaw {
                group: group.to_string(),
                cancel_in_progress: Some(cancel.clone()),
                queue: Some(queue.to_string()),
            },
            effective: ConcurrencyEffective {
                group: group.to_string(),
                cancel_in_progress: cancel,
                queue: queue.to_string(),
            },
        }
    }

    pub(in crate::workflow_topology_policy) fn workflow(
        path: &str,
        concurrency: Option<WorkflowConcurrency>,
        job_keys: &[&str],
    ) -> WorkflowNode {
        WorkflowNode {
            id: path.to_string(),
            path: path.to_string(),
            name: path.to_string(),
            callable: false,
            workflow_call: None,
            triggers: Vec::new(),
            job_ids: job_keys.iter().map(|key| format!("{path}#{key}")).collect(),
            concurrency,
            env: None,
            secret_references: None,
        }
    }

    pub(in crate::workflow_topology_policy) fn job(
        path: &str,
        key: &str,
        concurrency: Option<WorkflowConcurrency>,
    ) -> WorkflowJobNode {
        WorkflowJobNode {
            id: format!("{path}#{key}"),
            workflow_id: path.to_string(),
            key: key.to_string(),
            kind: JobKind::Job,
            name: None,
            condition: None,
            matrix: None,
            concurrency,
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
        }
    }

    pub(in crate::workflow_topology_policy) fn topology(
        workflows: Vec<WorkflowNode>,
        jobs: Vec<WorkflowJobNode>,
    ) -> WorkflowTopology {
        WorkflowTopology {
            schema_version: 1,
            workflows,
            jobs,
            edges: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}
