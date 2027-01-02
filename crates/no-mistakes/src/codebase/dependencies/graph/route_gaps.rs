/// One projection for this graph's file universe and resolver. Swift and
/// TypeScript collectors can request it independently, in either order.
#[derive(Default)]
struct RouteProjection {
    project: OnceLock<ProjectRoutes>,
    mounts: OnceLock<Vec<crate::server_routes::Diagnostic>>,
    clients: std::sync::Mutex<BTreeSet<(NodeId, EdgeKind)>>,
    uncertain_edges: std::sync::Mutex<FxHashMap<(FileNode, FileNode, EdgeKind), bool>>,
}

#[derive(Default)]
struct ProjectRoutes {
    routes: Vec<crate::server_routes::ServerRoute>,
    omissions: Vec<crate::server_routes::Diagnostic>,
}

impl ProjectRoutes {
    fn from_report(report: crate::server_routes::ProjectReport) -> Self {
        Self {
            routes: report.routes,
            omissions: report
                .diagnostics
                .into_iter()
                .filter(|diagnostic| {
                    !diagnostic.affected_files.is_empty()
                        || diagnostic.message == crate::server_routes::Diagnostic::UNKNOWN_AUTOLOAD
                })
                .collect(),
        }
    }
}

impl RouteProjection {
    fn routes(&self, inputs: ProjectRouteDefInputs<'_>) -> &[crate::server_routes::ServerRoute] {
        &self
            .project
            .get_or_init(|| collect_project_server_routes(inputs))
            .routes
    }

    fn incomplete(&self) -> bool {
        self.project.get().is_some_and(|p| !p.omissions.is_empty())
    }

    fn client(&self, path: &Path, kind: EdgeKind) {
        if self.incomplete() {
            self.record_client(NodeId::file(path), kind);
        }
    }

    fn record_client(&self, node: NodeId, kind: EdgeKind) {
        self.clients
            .lock()
            .expect("route clients")
            .insert((node, kind));
    }

    fn record_edge_certainty(&self, from: &NodeId, to: &NodeId, kind: EdgeKind, uncertain: bool) {
        if let (NodeId::File(from), NodeId::File(to)) = (from, to) {
            self.uncertain_edges
                .lock()
                .expect("uncertain route edges")
                .entry((from.clone(), to.clone(), kind))
                .and_modify(|u| *u &= uncertain)
                .or_insert(uncertain);
        }
    }

    fn finish(&self) -> RouteGaps {
        RouteGaps {
            mounts: self.mounts.get().cloned().unwrap_or_default(),
            omissions: self
                .project
                .get()
                .map(|p| p.omissions.clone())
                .unwrap_or_default(),
            clients: std::mem::take(&mut *self.clients.lock().expect("route clients")),
            uncertain_edges: std::mem::take(
                &mut *self.uncertain_edges.lock().expect("uncertain route edges"),
            ),
        }
    }
}

#[derive(Default)]
struct RouteGaps {
    mounts: Vec<crate::server_routes::Diagnostic>,
    omissions: Vec<crate::server_routes::Diagnostic>,
    clients: BTreeSet<(NodeId, EdgeKind)>,
    uncertain_edges: FxHashMap<(FileNode, FileNode, EdgeKind), bool>,
}

impl DepGraph {
    pub fn mount_gaps(&self) -> &[crate::server_routes::Diagnostic] {
        &self.route_gaps.mounts
    }

    pub fn route_omissions(&self) -> &[crate::server_routes::Diagnostic] {
        &self.route_gaps.omissions
    }

    /// Ordinary traversals report these gaps without fabricating edges.
    /// Only the test planner follows possible links to omitted handlers.
    pub fn link_route_gaps(&mut self) {
        if self.route_gaps.clients.is_empty() {
            return;
        }
        let targets: BTreeSet<_> = self
            .route_omissions()
            .iter()
            .flat_map(|gap| &gap.affected_files)
            .map(|file| crate::config::resolve(&self.root, Path::new(file)))
            .collect();
        let mut edges = Vec::new();
        for (source, kind) in &self.route_gaps.clients {
            for target in &targets {
                if source.as_file() != Some(target.as_path()) {
                    edges.push((source.clone(), NodeId::file(target), *kind));
                }
            }
        }
        self.append_canonical_edges(edges);
    }

    pub(super) fn route_diagnostics(
        &self,
        answered: &[&Path],
        dependencies: bool,
        wants: impl Fn(EdgeKind) -> bool,
    ) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
        use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
        if self.route_omissions().is_empty() && self.mount_gaps().is_empty() {
            return Vec::new();
        }
        let paths: FxHashSet<_> = answered.iter().copied().collect();
        let client = self.route_gaps.clients.iter().any(|(file, kind)| {
            wants(*kind) && file.as_file().is_some_and(|path| paths.contains(path))
        });
        if dependencies && !client {
            return Vec::new();
        }
        self.route_omissions()
            .iter()
            .chain(self.mount_gaps().iter().filter(|gap| {
                !dependencies
                    && wants(EdgeKind::HttpCall)
                    && (gap.file.ends_with(".go") || gap.file.ends_with(".rs"))
            }))
            .filter_map(|gap| {
                let candidates: Vec<_> = gap
                    .affected_files
                    .iter()
                    .map(|file| crate::config::resolve(&self.root, Path::new(file)))
                    .collect();
                if !dependencies
                    && !candidates.is_empty()
                    && !candidates.iter().any(|p| paths.contains(p.as_path()))
                {
                    return None;
                }
                Some(TsConfigDiagnostic {
                    kind: TsConfigDiagnosticKind::OmittedServerRoute,
                    config: None,
                    file: Some(crate::config::resolve(&self.root, Path::new(&gap.file))),
                    line: Some(gap.line as u32),
                    detail: gap.message.clone(),
                    candidates,
                })
            })
            .collect()
    }
}
