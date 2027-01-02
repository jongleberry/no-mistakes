/// One entry of `files` in the structured output, by the kind of node.
#[derive(Serialize)]
#[serde(untagged)]
enum OutputNode {
    File(OutputFile),
    Symbol(OutputSymbol),
    QueueJob(OutputQueueJob),
    WorkflowJob(OutputWorkflowJob),
    WorkflowStep(OutputWorkflowStep),
    TrpcProcedure(OutputTrpcProcedure),
    Module(OutputModule),
}

#[derive(Serialize)]
struct OutputFile {
    path: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    roles: Vec<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    uncertain: bool,
}

#[derive(Serialize)]
struct OutputSymbol {
    file: String,
    symbol: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}

#[derive(Serialize)]
struct OutputQueueJob {
    #[serde(rename = "queueFile")]
    queue_file: String,
    #[serde(rename = "queueName", skip_serializing_if = "Option::is_none")]
    queue_name: Option<String>,
    job: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}

#[derive(Serialize)]
struct OutputModule {
    module: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}

#[derive(Serialize)]
struct OutputWorkflowJob {
    #[serde(rename = "workflowFile")]
    workflow_file: String,
    job: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}

#[derive(Serialize)]
struct OutputWorkflowStep {
    #[serde(rename = "workflowFile")]
    workflow_file: String,
    job: String,
    step: usize,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}

#[derive(Serialize)]
struct OutputTrpcProcedure {
    #[serde(rename = "routerFile")]
    router_file: String,
    procedure: String,
    depth: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    via: Vec<&'static str>,
}
