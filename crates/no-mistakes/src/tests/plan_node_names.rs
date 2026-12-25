/// The name of a graph node in a plan and its reasons, with `/` separators.
pub(crate) fn slash_node_name(node: &NodeId, root: &Path) -> String {
    match node {
        NodeId::File(p) => no_mistakes::codebase::ts_source::relative_slash_path(root, p),
        NodeId::Symbol { file, symbol, .. } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, file);
            format!("{}#{}", rel, symbol)
        }
        NodeId::Module(specifier) => specifier.to_string(),
        NodeId::QueueJob {
            queue_file,
            job,
            queue,
        } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, queue_file);
            format!("{}#{}", rel, queue_job_label(queue.as_deref(), job))
        }
        NodeId::WorkflowJob { workflow_file, job } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, workflow_file);
            format!("{}#job:{job}", rel)
        }
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, workflow_file);
            format!("{}#job:{job}/step:{step}", rel)
        }
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, router_file);
            format!("{}#procedure:{procedure}", rel)
        }
    }
}
