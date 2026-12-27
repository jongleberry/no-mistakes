//! Resolve writes after collecting declarations, hoisted vars included.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;

mod array_shares;
mod assignment_shares;
mod components;
mod defaulted;
mod escapes;
mod facade;
mod iterable_shares;
mod keyed_index;
mod member_targets;
mod object_targets;
mod pattern_shares;
mod readers;
mod root_names;
mod shares;
mod target_defaults;
mod targets;
mod visit;

#[derive(Default)]
struct Scope {
    parent: usize,
    var: usize,
    deferred: bool,
    names: FxHashSet<String>,
    writes: FxHashSet<String>,
    reads: FxHashSet<String>,
    /// Names declared here that a nested function mentions.
    captured: FxHashSet<String>,
    /// Bindings whose object a member write targets in or under this scope.
    mutated: FxHashSet<String>,
    readers: FxHashMap<String, Option<String>>,
    escaped: FxHashMap<String, u32>,
}

#[derive(Default)]
pub(in crate::embedded::walk) struct Assigned {
    scopes: Vec<Scope>,
    pub(super) effects: std::collections::BTreeSet<u32>,
    sites: FxHashMap<u32, usize>,
    current: usize,
    deferred_inits: usize,
    outer_loop: Option<oxc_span::Span>,
    /// Expression names bind in their own scope on entry.
    pending_self_name: Option<String>,
    pending: Vec<(usize, String)>,
    /// Member-write roots with the write's scope, resolved at the end.
    pending_mutations: Vec<(usize, String)>,
    /// Sharing edges with the walk's scope, resolved at the end.
    pending_shares: Vec<(usize, String, String)>,
    /// Element sources a for-of head declaration shares, consumed by the
    /// first declaration inside the statement — the head itself.
    pub(super) iterable_shares: Option<Vec<String>>,
    /// Scope, root, optional bare callee and call end, resolved after declarations.
    pub(super) pending_escapes: Vec<(usize, String, Option<String>, u32)>,
    /// Resolved share edges: the first binding's object is the second's,
    /// so a member write through either mutates both.
    shares: Vec<components::ShareEdge>,
    /// Sharing components with precomputed mutation flags, built once the
    /// edges resolve: capture checks look up instead of traversing.
    components: Option<components::Components>,
}

impl Assigned {
    pub(super) fn collect(program: &Program<'_>) -> Self {
        let mut assigned = Self::default();
        assigned.visit_program(program);
        for (scope, name) in std::mem::take(&mut assigned.pending) {
            let owner = assigned.owner(scope, &name);
            assigned.scopes[owner].writes.insert(name);
        }
        for (scope, name) in std::mem::take(&mut assigned.pending_mutations) {
            let owner = assigned.owner(scope, &name);
            assigned.scopes[owner].mutated.insert(name);
        }
        assigned.resolve_escapes();
        for (scope, local, source) in std::mem::take(&mut assigned.pending_shares) {
            // Linking through an import would join unrelated local holders.
            let source_scope = assigned.owner(scope, &source);
            if !assigned.scopes[source_scope].names.contains(&source) {
                continue;
            }
            let local = (assigned.owner(scope, &local), local);
            assigned.shares.push((local, (source_scope, source)));
        }
        {
            let components = components::Components::build(&assigned.shares, |scope, name| {
                let scope = &assigned.scopes[scope];
                (
                    scope.mutated.contains(name),
                    scope.escaped.get(name).copied(),
                )
            });
            assigned.components = Some(components);
        }
        for scope in 0..assigned.scopes.len() {
            for name in std::mem::take(&mut assigned.scopes[scope].reads) {
                let owner = assigned.owner(scope, &name);
                if assigned.scopes[owner].var != assigned.scopes[scope].var {
                    assigned.scopes[owner].captured.insert(name);
                }
            }
        }
        assigned
    }

    fn owner(&self, mut scope: usize, name: &str) -> usize {
        // Unresolved writes share a conservative file-level fallback.
        while scope != 0 && !self.scopes[scope].names.contains(name) {
            scope = self.scopes[scope].parent;
        }
        scope
    }

    pub(super) fn contains(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_none_or(|&scope| self.scopes[self.owner(scope, name)].writes.contains(name))
    }

    /// Whether a function nested in the scope that declares `name` mentions it,
    /// also when that function is written after the call at `position`.
    pub(super) fn is_captured(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_none_or(|&scope| self.scopes[self.owner(scope, name)].captured.contains(name))
    }

    /// Whether a bare callee resolves to a binding the file itself declares
    /// at `position` — the line the escape resolution draws: a local function
    /// is unproven, while an undeclared one is an import or a global.
    pub(in crate::embedded::walk) fn declares_locally(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_none_or(|&scope| self.scopes[self.owner(scope, name)].names.contains(name))
    }

    /// Whether the binding `name` resolves to at `position` has its object
    /// targeted by a member write anywhere in the program. A read across a
    /// function boundary cannot know whether the mutation ran before the
    /// invocation, whatever order the statements walk in.
    pub(in crate::embedded::walk) fn mutates_object(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_none_or(|&scope| self.scopes[self.owner(scope, name)].mutated.contains(name))
    }

    pub(super) fn note_member_write_root(&mut self, expression: &oxc_ast::ast::Expression<'_>) {
        let mut roots = Vec::new();
        root_names::write_root_names(expression, &mut roots);
        for root in roots {
            self.pending_mutations.push((self.current, root));
        }
    }

    /// Whether the object behind the binding of `name` at `position` is
    /// targeted by a member write through itself or any binding sharing it,
    /// including copies declared after the read; the scan is program-wide
    /// exactly as the one above.
    pub(in crate::embedded::walk) fn mutates_shared(&self, name: &str, position: u32) -> bool {
        self.sites.get(&position).is_none_or(|&site| {
            let owner = self.owner(site, name);
            self.components
                .as_ref()
                .and_then(|components| components.mutated(owner, name))
                .unwrap_or_else(|| self.scopes[owner].mutated.contains(name))
        })
    }

    pub(super) fn note_share(&mut self, local: &str, source: &str) {
        self.pending_shares
            .push((self.current, local.to_owned(), source.to_owned()));
    }

    pub(super) fn is_module_binding(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_some_and(|&scope| self.owner(scope, name) == 0)
    }

    fn bind(&mut self, scope: usize, pattern: &oxc_ast::ast::BindingPattern<'_>) {
        crate::embedded::walk::resolve::for_each_bound_name(pattern, &mut |name| {
            self.scopes[scope].names.insert(name.to_owned());
        });
    }

    fn write(&mut self, name: &str) {
        self.pending.push((self.current, name.to_owned()));
    }

    fn write_pattern(&mut self, pattern: &oxc_ast::ast::BindingPattern<'_>) {
        crate::embedded::walk::resolve::for_each_bound_name(pattern, &mut |name| self.write(name));
    }
}
