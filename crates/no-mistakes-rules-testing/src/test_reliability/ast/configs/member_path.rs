use super::super::Collector;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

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

pub(super) struct MemberPath<'ast> {
    first: Option<Option<&'ast str>>,
    last: Option<&'ast str>,
    depth: usize,
}

impl<'ast> MemberPath<'ast> {
    pub(super) fn new() -> Self {
        Self {
            first: None,
            last: None,
            depth: 0,
        }
    }

    pub(super) fn step(&mut self, parent: AstKind<'ast>, span: Span) -> bool {
        match parent {
            AstKind::StaticMemberExpression(read) if read.object.span() == span => {
                let name = read.property.name.as_str();
                self.first.get_or_insert(Some(name));
                self.last = Some(name);
                self.depth += 1;
                true
            }
            AstKind::ComputedMemberExpression(read) if read.object.span() == span => {
                self.first.get_or_insert(computed_key_str(&read.expression));
                self.last = computed_key_str(&read.expression);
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
}

pub(super) fn is_unconditional_in_scope<'a>(
    mut parents: impl Iterator<Item = AstKind<'a>>,
    same_scope: bool,
) -> bool {
    if !same_scope {
        return false;
    }
    let Some(first) = parents.find(|kind| !is_transparent_wrapper(*kind)) else {
        return false;
    };
    if !matches!(first, AstKind::ExpressionStatement(_)) {
        return false;
    }
    for parent in parents {
        match parent {
            AstKind::BlockStatement(_) => continue,
            AstKind::Program(_) | AstKind::FunctionBody(_) => return true,
            _ => return false,
        }
    }
    false
}

impl Collector<'_, '_> {
    pub(super) fn alias_target(&self, reference: NodeId) -> Option<SymbolId> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        for parent in nodes.ancestor_kinds(reference) {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::VariableDeclarator(decl)
                    if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                {
                    if let BindingPattern::BindingIdentifier(bid) = &decl.id {
                        bid.symbol_id.get()
                    } else {
                        None
                    }
                }
                AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                    if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left {
                        self.bindings.symbol(ident)
                    } else {
                        None
                    }
                }
                _ => None,
            };
        }
        None
    }
}
