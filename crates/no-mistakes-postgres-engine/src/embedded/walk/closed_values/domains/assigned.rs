//! Resolve writes after collecting declarations, including hoisted vars and
//! captures of bindings declared later. The Oxc walk supplies lexical scopes.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;

mod escapes;
mod shares;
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
}

#[derive(Default)]
pub(in crate::embedded::walk) struct Assigned {
    scopes: Vec<Scope>,
    pub(super) effects: std::collections::BTreeSet<u32>,
    sites: FxHashMap<u32, usize>,
    current: usize,
    deferred_inits: usize,
    pending: Vec<(usize, String)>,
    /// Member-write roots with the scope the write walks in, resolved to
    /// their bindings once every declaration is known.
    pending_mutations: Vec<(usize, String)>,
    /// Sharing edges with the scope the declaration walks in, resolved to
    /// their bindings once every declaration is known.
    pending_shares: Vec<(usize, String, String)>,
    /// Arguments to bare callees with the callee name, resolved to mutations
    /// once every declaration is known.
    pub(super) pending_escapes: Vec<(usize, String, String)>,
    /// Resolved share edges: the object behind the first binding is the one
    /// behind the second, so a member write through either mutates both.
    shares: Vec<((usize, String), (usize, String))>,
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
            // An undeclared name — an import above all — is completion-owned,
            // never a local sharing participant. Edging to one would chain
            // every holder of the shared fragment together across sibling
            // scopes, so a write through one copy degraded them all.
            let source_scope = assigned.owner(scope, &source);
            if !assigned.scopes[source_scope].names.contains(&source) {
                continue;
            }
            let local = (assigned.owner(scope, &local), local);
            assigned.shares.push((local, (source_scope, source)));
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
        if let Some(root) = targets::write_root_name(expression) {
            self.pending_mutations.push((self.current, root));
        }
    }

    /// Whether the object behind the binding of `name` at `position` is
    /// targeted by a member write through itself or any binding sharing it,
    /// including copies declared after the read. A nested function's body
    /// walks before the sibling declarations around its call, so walk-order
    /// edges cannot answer this; the scan is program-wide.
    pub(in crate::embedded::walk) fn mutates_shared(&self, name: &str, position: u32) -> bool {
        self.sites.get(&position).is_none_or(|&site| {
            let start = (self.owner(site, name), name.to_string());
            let mut component = vec![start];
            let mut at = 0;
            while at < component.len() {
                let current = component[at].clone();
                at += 1;
                for (copy, source) in &self.shares {
                    for (from, to) in [(copy, source), (source, copy)] {
                        if *from == current && !component.contains(to) {
                            component.push(to.clone());
                        }
                    }
                }
            }
            component
                .iter()
                .any(|(scope, name)| self.scopes[*scope].mutated.contains(name))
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

impl ScopeVisitor<'_> {
    /// Whether a nested function may change what `name` holds before the call
    /// at `position` reads it.
    pub(in crate::embedded::walk) fn is_captured(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.is_captured(name, position)
    }

    /// Whether the binding of `name` at `position` is written anywhere after
    /// its declarator. The scan is lexical, so a shadowed same spelling does not
    /// write the binding.
    pub(in crate::embedded::walk) fn is_written(&self, name: &str, position: u32) -> bool {
        self.domains().reassigned.contains(name, position)
    }
}
