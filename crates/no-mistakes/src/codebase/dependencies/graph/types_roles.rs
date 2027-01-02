/// Bitset describing whether an import edge or traversal hit represents the
/// TypeScript compiler's target, runtime execution, or both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ImportRoles(u8);

impl ImportRoles {
    pub const EMPTY: Self = Self(0);
    pub const COMPILER: Self = Self(1);
    pub const RUNTIME: Self = Self(2);
    pub const BOTH: Self = Self(3);

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Deterministic slice of role labels (`compiler`, then `runtime`).
    pub fn as_strs(self) -> Vec<&'static str> {
        let mut out = Vec::with_capacity(2);
        if self.contains(Self::COMPILER) {
            out.push("compiler");
        }
        if self.contains(Self::RUNTIME) {
            out.push("runtime");
        }
        out
    }
}

pub(crate) type EdgeRoles = FxHashMap<(FileNode, FileNode, EdgeKind), ImportRoles>;

pub(crate) fn merge_edge_role(
    roles: &mut EdgeRoles,
    from: &NodeId,
    to: &NodeId,
    kind: EdgeKind,
    role: ImportRoles,
) {
    if role.is_empty() {
        return;
    }
    if let (NodeId::File(from), NodeId::File(to)) = (from, to) {
        let slot = roles
            .entry((from.clone(), to.clone(), kind))
            .or_insert(ImportRoles::EMPTY);
        *slot = slot.union(role);
    }
}

pub(crate) fn merge_edge_roles_map(dst: &mut EdgeRoles, src: EdgeRoles) {
    for (key, role) in src {
        let slot = dst.entry(key).or_insert(ImportRoles::EMPTY);
        *slot = slot.union(role);
    }
}

struct SetupTraversal {
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
    mapped_roles: EdgeRoles,
}

impl SetupTraversal {
    fn new(graph: &DepGraph) -> Self {
        let materialized = graph.materialize_vitest_setup_with_provenance(None);
        // Record runner aliases before deduplication so an existing compiler
        // edge to the same file also gains its runtime role.
        let mut mapped_roles = fx_map();
        for edge in &materialized.edges {
            if edge.kind == EdgeKind::Import
                && edge.to.as_file().is_some_and(|p| is_indexable(p) && !is_declaration_path(p))
            {
                merge_edge_role(&mut mapped_roles, &edge.from, &edge.to, edge.kind, ImportRoles::RUNTIME);
            }
        }
        let mut overlay = crate::edge_index::SetupEdgeOverlay::from_setup_edges(
            &graph.edges,
            materialized.edges,
            |(node, kind)| adjacency_sort_key(node, *kind),
        );
        let removed = graph.superseded_alias_resource_edges(
            &materialized.setup_targets,
            &materialized.emitted_aliases,
            &materialized.known_files,
        );
        if !removed.is_empty() {
            overlay.remove_base_edges(&graph.edges, removed);
        }
        Self { overlay, mapped_roles }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct EdgeRoleView<'a> {
    graph: &'a DepGraph,
    reverse: bool,
    scope: angular_edges::ReplacementScope<'a>,
}

impl<'a> EdgeRoleView<'a> {
    pub(crate) const fn forward(graph: &'a DepGraph) -> Self {
        Self {
            graph,
            reverse: false,
            scope: angular_edges::ReplacementScope::All,
        }
    }

    pub(crate) const fn reverse(graph: &'a DepGraph) -> Self {
        Self {
            graph,
            reverse: true,
            scope: angular_edges::ReplacementScope::All,
        }
    }

    pub(crate) const fn scoped(self, scope: angular_edges::ReplacementScope<'a>) -> Self {
        Self { scope, ..self }
    }

    /// Whether this traversal may cross the edge. Only replacement edges are
    /// ever refused, so one path stays inside a single build.
    pub(crate) fn admits(self, node: &NodeId, neighbor: &NodeId, kind: EdgeKind) -> bool {
        if kind != EdgeKind::AngularFileReplacement {
            return true;
        }
        let (importer, replacement) = if self.reverse { (neighbor, node) } else { (node, neighbor) };
        match self.scope {
            angular_edges::ReplacementScope::All => true,
            angular_edges::ReplacementScope::Without => false,
            angular_edges::ReplacementScope::Only(variant) => match (importer.as_file(), replacement.as_file()) {
                (Some(importer), Some(replacement)) => self
                    .graph
                    .angular
                    .provenance(importer, replacement)
                    .iter()
                    .any(|found| &found.variant == variant),
                _ => false,
            },
        }
    }

    pub(crate) fn get(self, node: &NodeId, neighbor: &NodeId, kind: EdgeKind) -> ImportRoles {
        if kind == EdgeKind::RouteImport {
            return ImportRoles::RUNTIME;
        }
        let pair = if self.reverse {
            (neighbor, node)
        } else {
            (node, neighbor)
        };
        let (NodeId::File(from), NodeId::File(to)) = pair else {
            return ImportRoles::EMPTY;
        };
        let key = (from.clone(), to.clone(), kind);
        let base = self.graph.edge_roles.get(&key).copied().unwrap_or_default();
        if kind == EdgeKind::Import {
            if let Some(setup) = self.graph.effective_edges.get() {
                return base.union(setup.mapped_roles.get(&key).copied().unwrap_or_default());
            }
        }
        base
    }

    pub(crate) fn is_uncertain(self, node: &NodeId, neighbor: &NodeId, kind: EdgeKind) -> bool {
        if !matches!(kind, EdgeKind::RouteRef | EdgeKind::HttpCall) {
            return false;
        }
        let pair = if self.reverse {
            (neighbor, node)
        } else {
            (node, neighbor)
        };
        let (NodeId::File(from), NodeId::File(to)) = pair else {
            return false;
        };
        self.graph
            .route_gaps
            .uncertain_edges
            .get(&(from.clone(), to.clone(), kind))
            .copied()
            .unwrap_or(false)
    }

    /// Symbol walks collapse re-exports to depth one. Capture the actual
    /// source before the walk advances to the next barrel.
    fn record(
        self,
        roles: &mut FxHashMap<NodeId, ImportRoles>,
        source: &NodeId,
        importer: &NodeId,
        kind: EdgeKind,
    ) {
        // A symbol identifies the file pair. Other imports between the same
        // files can contribute a runtime or compiler role independently.
        let mut role = self.get(source, importer, kind);
        for edge in [
            EdgeKind::Import, EdgeKind::TypeImport, EdgeKind::DynamicImport,
            EdgeKind::ConditionalDynamicImport, EdgeKind::Require, EdgeKind::ConditionalRequire,
            EdgeKind::RequireResolve, EdgeKind::WorkspaceImport, EdgeKind::WorkspaceTypeImport,
            EdgeKind::AssetImport,
        ] {
            if role == ImportRoles::BOTH { break; }
            if edge != kind {
                role = role.union(self.get(source, importer, edge));
            }
        }
        if !role.is_empty() {
            let current = roles.entry(importer.clone()).or_default();
            *current = current.union(role);
        }
    }
}
