use super::super::Collector;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use rustc_hash::FxHashSet;

mod call_guard;
mod guard;
pub(super) use guard::{write_guard, WriteGuard};

/// The list methods that change the list itself.
pub(super) const CHANGING: [&str; 9] = [
    "push",
    "unshift",
    "splice",
    "pop",
    "shift",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];

#[derive(Default)]
pub(super) struct AliasTargets {
    out: Vec<SymbolId>,
    seen: FxHashSet<SymbolId>,
    seen_decls: FxHashSet<usize>,
}

impl AliasTargets {
    pub(super) fn push(&mut self, sym: SymbolId) {
        if self.seen.insert(sym) {
            self.out.push(sym);
        }
    }

    pub(super) fn into_vec(self) -> Vec<SymbolId> {
        self.out
    }
}

pub(super) fn is_transparent_wrapper(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::TSAsExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::ChainExpression(_)
    )
}

pub(super) fn computed_key_str<'ast>(expr: &'ast Expression<'ast>) -> Option<&'ast str> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

fn is_prototype_segment(name: Option<&str>) -> bool {
    matches!(name, Some("__proto__" | "prototype" | "constructor"))
}

#[derive(Default)]
pub(super) struct MemberPath<'ast> {
    first: Option<Option<&'ast str>>,
    last: Option<&'ast str>,
    depth: usize,
    has_prototype: bool,
}

impl<'ast> MemberPath<'ast> {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn step(&mut self, parent: AstKind<'ast>, span: Span) -> bool {
        match parent {
            AstKind::StaticMemberExpression(read) if read.object.span() == span => {
                let name = read.property.name.as_str();
                self.first.get_or_insert(Some(name));
                self.last = Some(name);
                self.has_prototype |= is_prototype_segment(Some(name));
                self.depth += 1;
                true
            }
            AstKind::ComputedMemberExpression(read) if read.object.span() == span => {
                let key = computed_key_str(&read.expression);
                self.first.get_or_insert(key);
                self.last = key;
                self.has_prototype |= is_prototype_segment(key);
                self.depth += 1;
                true
            }
            _ => false,
        }
    }

    /// Returns the property name only for a direct top-level member (`depth == 1`)
    /// with a static or string-literal key.
    pub(super) fn direct_property(&self) -> Option<&'ast str> {
        (self.depth == 1).then(|| self.first.flatten()).flatten()
    }

    pub(super) fn first_property(&self) -> Option<&'ast str> {
        self.first.flatten()
    }

    pub(super) fn last_property(&self) -> Option<&'ast str> {
        self.last
    }

    pub(super) fn is_mutating_call(&self) -> bool {
        self.last.is_some_and(|name| CHANGING.contains(&name))
    }

    pub(super) fn is_additive_call(&self) -> bool {
        self.last
            .is_some_and(|name| matches!(name, "push" | "unshift"))
    }

    pub(super) fn depth(&self) -> usize {
        self.depth
    }

    pub(super) fn has_member(&self) -> bool {
        self.depth > 0
    }

    pub(super) fn touches_prototype(&self) -> bool {
        self.has_prototype
    }
}

impl Collector<'_, '_> {
    pub(super) fn push_alias_targets(
        &self,
        symbol: SymbolId,
        reference: NodeId,
        is_primitive: bool,
        targets: &mut AliasTargets,
    ) {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut path = MemberPath::new();
        let mut in_container = false;
        let mut parents = nodes.ancestor_kinds(reference).peekable();
        while let Some(parent) = parents.next() {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            if !in_container && path.step(parent, span) {
                if self.is_provably_primitive_member(symbol, &path) {
                    return;
                }
                span = parent.span();
                continue;
            }
            if !is_primitive && !self.is_provably_primitive_member(symbol, &path) {
                if let Some(container) =
                    self.value_wrapper_kind(parent, parents.peek().copied(), span, true)
                {
                    in_container |= container;
                    span = parent.span();
                    continue;
                }
            }
            match parent {
                AstKind::VariableDeclarator(decl)
                    if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                {
                    if targets.seen_decls.insert(std::ptr::from_ref(decl).addr()) {
                        for bid in decl.id.get_binding_identifiers() {
                            self.read_constants.fn_cache.record_alias_binding_visit();
                            if let Some(target) = bid.symbol_id.get() {
                                targets.push(target);
                            }
                        }
                    }
                }
                AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                    if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left {
                        if let Some(target) = self.bindings.symbol(ident) {
                            targets.push(target);
                        }
                    }
                }
                _ => {}
            }
            return;
        }
    }
}
