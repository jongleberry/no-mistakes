use oxc_ast::ast::Expression;
use oxc_syntax::operator::UnaryOperator;

/// The branch of a condition that a configuration belongs to.
#[derive(Clone, Copy)]
pub(super) struct Choice<'ast> {
    pub(super) test: &'ast Expression<'ast>,
    pub(super) taken: bool,
}

impl<'ast> Choice<'ast> {
    /// `!test` that is taken is `test` that is not.
    pub(super) fn new(test: &'ast Expression<'ast>, taken: bool) -> Self {
        let mut choice = Self {
            test: test.get_inner_expression(),
            taken,
        };
        while let Expression::UnaryExpression(unary) = choice.test {
            if unary.operator != UnaryOperator::LogicalNot {
                break;
            }
            choice = Self {
                test: unary.argument.get_inner_expression(),
                taken: !choice.taken,
            };
        }
        choice
    }
}

/// The branches that a configuration needs. Deduplicated by AST identity so
/// shadowed bindings with identical text never collide.
#[derive(Clone, Default)]
pub(in super::super) struct Choices<'ast>(Vec<Choice<'ast>>);

impl<'ast> Choices<'ast> {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn iter(&self) -> std::slice::Iter<'_, Choice<'ast>> {
        self.0.iter()
    }

    pub(super) fn with(&self, choice: Choice<'ast>) -> Self {
        let mut next = self.clone();
        next.push(choice);
        next
    }

    pub(super) fn push(&mut self, choice: Choice<'ast>) {
        if !self
            .0
            .iter()
            .any(|known| known.taken == choice.taken && std::ptr::eq(known.test, choice.test))
        {
            self.0.push(choice);
        }
    }

    pub(super) fn and(&self, other: &Self) -> Self {
        let mut both = self.clone();
        for choice in &other.0 {
            both.push(*choice);
        }
        both
    }
}
