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

#[derive(Clone, Copy)]
pub(crate) struct EdgeRoleView<'a> {
    roles: &'a EdgeRoles,
    reverse: bool,
}

impl<'a> EdgeRoleView<'a> {
    pub(crate) const fn forward(roles: &'a EdgeRoles) -> Self {
        Self {
            roles,
            reverse: false,
        }
    }

    pub(crate) const fn reverse(roles: &'a EdgeRoles) -> Self {
        Self {
            roles,
            reverse: true,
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
        self.roles
            .get(&(from.clone(), to.clone(), kind))
            .copied()
            .unwrap_or(ImportRoles::EMPTY)
    }

    pub(crate) fn for_edges(self, node: &NodeId, neighbor: &NodeId, via: &[EdgeKind]) -> ImportRoles {
        via.iter().fold(ImportRoles::EMPTY, |acc, kind| {
            acc.union(self.get(node, neighbor, *kind))
        })
    }
}
