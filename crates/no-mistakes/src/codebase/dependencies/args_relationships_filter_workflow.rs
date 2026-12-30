fn workflow_edges() -> &'static [EdgeKind] {
    &[
        EdgeKind::WorkflowJob,
        EdgeKind::WorkflowStep,
        EdgeKind::WorkflowNeeds,
        EdgeKind::WorkflowUses,
        EdgeKind::WorkflowRun,
        EdgeKind::WorkflowArtifact,
    ]
}

fn workflow_relationship_edges(relationship: &RelationshipArg) -> Option<&'static [EdgeKind]> {
    match relationship {
        RelationshipArg::Workflow => Some(workflow_edges()),
        RelationshipArg::WorkflowJob => Some(&[EdgeKind::WorkflowJob]),
        RelationshipArg::WorkflowStep => Some(&[EdgeKind::WorkflowJob, EdgeKind::WorkflowStep]),
        RelationshipArg::WorkflowNeeds => Some(&[EdgeKind::WorkflowJob, EdgeKind::WorkflowNeeds]),
        RelationshipArg::WorkflowUses => Some(&[
            EdgeKind::WorkflowJob,
            EdgeKind::WorkflowStep,
            EdgeKind::WorkflowUses,
        ]),
        RelationshipArg::WorkflowRun => Some(&[
            EdgeKind::WorkflowJob,
            EdgeKind::WorkflowStep,
            EdgeKind::WorkflowRun,
        ]),
        RelationshipArg::WorkflowArtifact => Some(&[
            EdgeKind::WorkflowJob,
            EdgeKind::WorkflowStep,
            EdgeKind::WorkflowArtifact,
        ]),
        _ => None,
    }
}
