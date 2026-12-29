//! Validates reusable-workflow calls against their callee's declared
//! `workflow_call` contract (inputs, secrets, outputs), ported from
//! `call-contract-diagnostics.mts`. Only local calls resolving to a
//! callable workflow are checked — remote and non-callable targets are
//! opaque (already diagnosed elsewhere by [`super::topology_graph`]).

use super::case_insensitive_lookup::{CaseInsensitiveLookup, Resolution};
use super::model;
use super::parse::ParsedWorkflowOutputReference;
use super::topology_identifiers;
use secrets_outputs::{diagnose_outputs, diagnose_secrets};
use std::collections::HashMap;

mod literals;
mod secrets_outputs;

pub fn diagnose_workflow_call_contracts(
    workflows: &[model::WorkflowNode],
    jobs: &[model::WorkflowJobNode],
    edges: &[model::WorkflowTopologyEdge],
    output_references: &[ParsedWorkflowOutputReference],
    diagnostics: &mut Vec<model::WorkflowTopologyDiagnostic>,
) {
    diagnose_with_documents(&[], workflows, jobs, edges, output_references, diagnostics);
}

pub(super) fn diagnose_with_documents(
    documents: &[crate::ci_workflows::ParsedWorkflowDocument],
    workflows: &[model::WorkflowNode],
    jobs: &[model::WorkflowJobNode],
    edges: &[model::WorkflowTopologyEdge],
    output_references: &[ParsedWorkflowOutputReference],
    diagnostics: &mut Vec<model::WorkflowTopologyDiagnostic>,
) {
    let literals = literals::Literals::new(documents);
    let workflows_by_path: HashMap<String, &model::WorkflowNode> = workflows
        .iter()
        .map(|workflow| (workflow.path.clone(), workflow))
        .collect();
    let call_edges: Vec<&model::WorkflowCallEdge> = edges
        .iter()
        .filter_map(|edge| match edge {
            model::WorkflowTopologyEdge::Calls(call) => Some(call),
            _ => None,
        })
        .collect();

    for edge in &call_edges {
        let Some(callee) =
            resolved_callable_callee(edge.local, edge.to.as_deref(), &workflows_by_path)
        else {
            continue;
        };
        diagnose_inputs(edge, callee, &literals, diagnostics);
        diagnose_secrets(edge, callee, diagnostics);
    }
    diagnose_outputs(
        jobs,
        &call_edges,
        output_references,
        &workflows_by_path,
        diagnostics,
    );
}

fn resolved_callable_callee<'a>(
    local: bool,
    to: Option<&str>,
    workflows_by_path: &'a HashMap<String, &'a model::WorkflowNode>,
) -> Option<&'a model::WorkflowNode> {
    if !local {
        return None;
    }
    let callee = *workflows_by_path.get(to?)?;
    callee.callable.then_some(callee)
}

fn diagnose_inputs(
    edge: &model::WorkflowCallEdge,
    callee: &model::WorkflowNode,
    literals: &literals::Literals<'_>,
    diagnostics: &mut Vec<model::WorkflowTopologyDiagnostic>,
) {
    let Some(contract) = &callee.workflow_call else {
        return;
    };
    let declarations = CaseInsensitiveLookup::new(
        contract
            .inputs
            .iter()
            .map(|(key, value)| (key.clone(), value)),
    );
    let bindings = CaseInsensitiveLookup::new(
        edge.bindings
            .inputs
            .iter()
            .map(|(key, value)| (key.clone(), value)),
    );

    for (name, declaration) in declarations.unique_entries() {
        match bindings.resolve(name) {
            Resolution::Ambiguous => continue,
            Resolution::Missing => {
                if declaration.required {
                    diagnostics.push(call_diagnostic(
                        edge,
                        &callee.path,
                        model::DiagnosticCode::MissingWorkflowCallInput,
                        format!(
                            "{} does not provide required input {name} to {}",
                            edge.from, callee.path
                        ),
                    ));
                }
            }
            Resolution::Resolved { key, value } => {
                if let Some(message) =
                    literals.mismatch(edge, callee, key, value, declaration.input_type)
                {
                    diagnostics.push(call_diagnostic(
                        edge,
                        &callee.path,
                        model::DiagnosticCode::WorkflowCallInputTypeMismatch,
                        message,
                    ));
                }
            }
        }
    }
    for (name, _declaration) in bindings.unique_entries() {
        if !matches!(declarations.resolve(name), Resolution::Missing) {
            continue;
        }
        diagnostics.push(call_diagnostic(
            edge,
            &callee.path,
            model::DiagnosticCode::UnknownWorkflowCallInput,
            format!(
                "{} provides unknown input {name} to {}",
                edge.from, callee.path
            ),
        ));
    }
}

fn call_diagnostic(
    edge: &model::WorkflowCallEdge,
    callee_workflow_path: &str,
    code: model::DiagnosticCode,
    message: String,
) -> model::WorkflowTopologyDiagnostic {
    model::WorkflowTopologyDiagnostic::new(
        code,
        message,
        topology_identifiers::workflow_path_from_id(&edge.from),
    )
    .with_job(&edge.from)
    .with_call_job(&edge.from)
    .with_callee(callee_workflow_path)
}
