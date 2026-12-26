use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::ContentEq;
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

/// The branches that a configuration needs. Two conditions with the same text
/// count as the same condition.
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
        let mut known = self.0.iter();
        if !known.any(|known| known.taken == choice.taken && known.test.content_eq(choice.test)) {
            self.0.push(choice);
        }
    }

    pub(super) fn contradict(&self, choice: Choice<'ast>) -> bool {
        self.0
            .iter()
            .any(|known| known.taken != choice.taken && known.test.content_eq(choice.test))
    }

    /// Whether both can hold at once.
    pub(super) fn allow(&self, other: &Self) -> bool {
        !other.0.iter().any(|choice| self.contradict(*choice))
    }

    pub(super) fn and(&self, other: &Self) -> Self {
        let mut both = self.clone();
        for choice in &other.0 {
            both.push(*choice);
        }
        both
    }

    /// The branch of `value` that these choices leave.
    pub(super) fn branch(&self, value: &'ast Expression<'ast>) -> &'ast Expression<'ast> {
        let mut value = value;
        while let Expression::ConditionalExpression(choice) = unwrap_ts_wrappers(value) {
            value = if self.contradict(Choice::new(&choice.test, false)) {
                &choice.consequent
            } else if self.contradict(Choice::new(&choice.test, true)) {
                &choice.alternate
            } else {
                break;
            };
        }
        value
    }
}
