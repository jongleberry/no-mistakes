fn queue_job_flow_node(
    id: String,
    depth: usize,
    root: &Path,
    queue_file: &Path,
    queue_name: Option<&str>,
    job: &str,
) -> FlowNode {
    FlowNode {
        id,
        kind: "queue-job",
        depth,
        file: None,
        symbol: None,
        module: None,
        queue_file: Some(relative(root, queue_file)),
        queue_name: queue_name.map(str::to_string),
        job: Some(job.to_string()),
        workflow_file: None,
        step: None,
        router_file: None,
        procedure: None,
    }
}
