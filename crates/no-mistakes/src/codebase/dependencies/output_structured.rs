use serde::Serialize;

include!("output_structured_nodes.rs");

#[derive(Serialize)]
struct Output {
    roots: Vec<String>,
    files: Vec<OutputNode>,
}

#[derive(Serialize)]
struct OutputWithDiagnostics<'a> {
    roots: Vec<String>,
    files: Vec<OutputNode>,
    diagnostics: &'a [crate::codebase::ts_resolver::TsConfigDiagnostic],
    tsconfig_provenance: &'a [crate::codebase::ts_resolver::TsConfigProvenance],
}

fn build_output_with_diagnostics<'a>(
    roots: &[String],
    entries: &[NodeEntry],
    root_dir: &Path,
    diagnostics: &'a [crate::codebase::ts_resolver::TsConfigDiagnostic],
    provenance: &'a [crate::codebase::ts_resolver::TsConfigProvenance],
) -> OutputWithDiagnostics<'a> {
    let Output { roots, files } = build_output(roots, entries, root_dir);
    OutputWithDiagnostics {
        roots,
        files,
        diagnostics,
        tsconfig_provenance: provenance,
    }
}

fn build_output(roots: &[String], entries: &[NodeEntry], root_dir: &Path) -> Output {
    Output {
        roots: roots.to_vec(),
        files: entries
            .iter()
            .map(|entry| {
                let via: Vec<&'static str> = entry.via.iter().map(|k| k.as_str()).collect();
                match &entry.node {
                    NodeId::File(path) => {
                        let rel = path.strip_prefix(root_dir).unwrap_or(path);
                        OutputNode::File(OutputFile {
                            path: rel.display().to_string(),
                            depth: entry.depth,
                            via,
                            roles: entry.roles.as_strs(),
                            uncertain: entry.uncertain,
                        })
                    }
                    NodeId::Symbol { file, symbol, .. } => {
                        let rel = file.strip_prefix(root_dir).unwrap_or(file);
                        OutputNode::Symbol(OutputSymbol {
                            file: rel.display().to_string(),
                            symbol: symbol.to_string(),
                            depth: entry.depth,
                            via,
                        })
                    }
                    NodeId::QueueJob {
                        queue_file,
                        job,
                        queue,
                    } => {
                        let rel = queue_file
                            .strip_prefix(root_dir)
                            .unwrap_or(queue_file.as_ref());
                        OutputNode::QueueJob(OutputQueueJob {
                            queue_file: rel.display().to_string(),
                            queue_name: queue.as_deref().map(|name| (**name).to_string()),
                            job: job.to_string(),
                            depth: entry.depth,
                            via,
                        })
                    }
                    NodeId::WorkflowJob { workflow_file, job } => {
                        let rel = workflow_file
                            .strip_prefix(root_dir)
                            .unwrap_or(workflow_file.as_ref());
                        OutputNode::WorkflowJob(OutputWorkflowJob {
                            workflow_file: rel.display().to_string(),
                            job: job.to_string(),
                            depth: entry.depth,
                            via,
                        })
                    }
                    NodeId::WorkflowStep {
                        workflow_file,
                        job,
                        step,
                    } => {
                        let rel = workflow_file
                            .strip_prefix(root_dir)
                            .unwrap_or(workflow_file.as_ref());
                        OutputNode::WorkflowStep(OutputWorkflowStep {
                            workflow_file: rel.display().to_string(),
                            job: job.to_string(),
                            step: *step,
                            depth: entry.depth,
                            via,
                        })
                    }
                    NodeId::Module(specifier) => OutputNode::Module(OutputModule {
                        module: specifier.to_string(),
                        depth: entry.depth,
                        via,
                    }),
                    NodeId::TrpcProcedure {
                        router_file,
                        procedure,
                    } => {
                        let rel = router_file
                            .strip_prefix(root_dir)
                            .unwrap_or(router_file.as_ref());
                        OutputNode::TrpcProcedure(OutputTrpcProcedure {
                            router_file: rel.display().to_string(),
                            procedure: procedure.to_string(),
                            depth: entry.depth,
                            via,
                        })
                    }
                }
            })
            .collect(),
    }
}
