use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;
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
                self.last = Some("");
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

    pub(super) fn is_mutating_call(&self) -> bool {
        self.last.is_some_and(|name| CHANGING.contains(&name))
    }

    pub(super) fn has_member(&self) -> bool {
        self.depth > 0
    }
}
