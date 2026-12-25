#[derive(Clone, Copy)]
enum TraverseDirection {
    Deps,
    Dependents,
}

struct Traversal<'a> {
    graph: &'a DepGraph,
    root: &'a Path,
    max_depth: usize,
    allowed: Option<&'a HashSet<EdgeKind>>,
    nodes: &'a mut BTreeMap<String, FlowNode>,
    edges: &'a mut BTreeSet<FlowEdge>,
}

impl Traversal<'_> {
    fn traverse(&mut self, target: &NodeId, direction: TraverseDirection) -> Result<()> {
        let mut queue = VecDeque::from([(target.clone(), 0usize)]);
        let mut seen = BTreeMap::from([(node_key(target, self.root), 0usize)]);
        let mut check_counter = 0u32;
        while let Some((node, depth)) = queue.pop_front() {
            check_counter += 1;
            check_traversal_timeout(check_counter)?;
            if depth >= self.max_depth {
                continue;
            }
            let neighbors = match direction {
                TraverseDirection::Deps => self.graph.dependencies_of_node(&node),
                TraverseDirection::Dependents => self.graph.dependents_of_node(&node),
            };
            let Some(neighbors) = neighbors else {
                continue;
            };
            let skip_symbol_owner_bridge = matches!(&node, NodeId::Symbol { .. }) && depth == 0;
            for (neighbor, kind) in neighbors {
                if matches!(direction, TraverseDirection::Dependents) && skip_symbol_owner_bridge {
                    if let (NodeId::Symbol { file: owner, .. }, NodeId::File(neighbor_file)) =
                        (&node, neighbor)
                    {
                        if neighbor_file == owner {
                            continue;
                        }
                    }
                }
                if self.allowed.is_some_and(|allowed| !allowed.contains(kind)) {
                    continue;
                }
                let (from, to) = match direction {
                    TraverseDirection::Deps => (&node, neighbor),
                    TraverseDirection::Dependents => (neighbor, &node),
                };
                if self.graph.is_module_read_edge(from, to, *kind) {
                    continue;
                }
                let next_depth = depth + 1;
                insert_node(self.nodes, neighbor, self.root, next_depth);
                self.edges.insert(FlowEdge {
                    from: node_key(from, self.root),
                    to: node_key(to, self.root),
                    kind: kind.as_str(),
                });
                let key = node_key(neighbor, self.root);
                let should_visit = match seen.get(&key) {
                    Some(existing) => next_depth < *existing,
                    None => true,
                };
                if should_visit {
                    seen.insert(key, next_depth);
                    queue.push_back((neighbor.clone(), next_depth));
                }
            }
        }
        crate::invocation::check_timeout()
    }
}

fn check_traversal_timeout(check_counter: u32) -> Result<()> {
    if check_counter.is_multiple_of(256) {
        crate::invocation::check_timeout()?;
    }
    Ok(())
}

fn insert_node(nodes: &mut BTreeMap<String, FlowNode>, node: &NodeId, root: &Path, depth: usize) {
    let key = node_key(node, root);
    nodes
        .entry(key)
        .and_modify(|existing| existing.depth = existing.depth.min(depth))
        .or_insert_with(|| flow_node(node, root, depth));
}

fn flow_node(node: &NodeId, root: &Path, depth: usize) -> FlowNode {
    let id = node_key(node, root);
    match node {
        NodeId::File(path) => FlowNode {
            id,
            kind: "file",
            depth,
            file: Some(relative(root, path)),
            symbol: None,
            module: None,
            queue_file: None,
            queue_name: None,
            job: None,
            workflow_file: None,
            step: None,
            router_file: None,
            procedure: None,
        },
        NodeId::Symbol { file, symbol, .. } => FlowNode {
            id,
            kind: "symbol",
            depth,
            file: Some(relative(root, file)),
            symbol: Some(symbol.to_string()),
            module: None,
            queue_file: None,
            queue_name: None,
            job: None,
            workflow_file: None,
            step: None,
            router_file: None,
            procedure: None,
        },
        NodeId::Module(module) => FlowNode {
            id,
            kind: "module",
            depth,
            file: None,
            symbol: None,
            module: Some(module.to_string()),
            queue_file: None,
            queue_name: None,
            job: None,
            workflow_file: None,
            step: None,
            router_file: None,
            procedure: None,
        },
        NodeId::QueueJob {
            queue_file,
            job,
            queue,
        } => {
            let queue = queue.as_deref().map(|name| &**name);
            queue_job_flow_node(id, depth, root, queue_file, queue, job)
        }
        NodeId::WorkflowJob { workflow_file, job } => FlowNode {
            id,
            kind: "workflow-job",
            depth,
            file: None,
            symbol: None,
            module: None,
            queue_file: None,
            queue_name: None,
            job: Some(job.to_string()),
            workflow_file: Some(relative(root, workflow_file)),
            step: None,
            router_file: None,
            procedure: None,
        },
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => FlowNode {
            id,
            kind: "workflow-step",
            depth,
            file: None,
            symbol: None,
            module: None,
            queue_file: None,
            queue_name: None,
            job: Some(job.to_string()),
            workflow_file: Some(relative(root, workflow_file)),
            step: Some(*step),
            router_file: None,
            procedure: None,
        },
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => trpc_procedure_flow_node(id, depth, root, router_file, procedure),
    }
}

include!("flow_query_traverse_queue.rs");
include!("flow_query_traverse_trpc.rs");

fn node_key(node: &NodeId, root: &Path) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(&node.display_name(root)))
}

fn relative(root: &Path, path: &Path) -> String {
    crate::codebase::ts_source::relative_slash_path(root, path)
}
