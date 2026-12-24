//! What a name is read from: its declaration, then its writes in order. A
//! write that always runs starts again from itself; one that reads the name
//! carries the earlier strings on.

use super::expression::unwrap;
use super::{Resolver, StaticValue};
use oxc_ast::ast::{AssignmentOperator, AssignmentTarget, Expression};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use oxc_syntax::node::NodeId;
use oxc_syntax::symbol::SymbolId;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Effect {
    /// Nothing from before is left.
    Replace,
    /// It would replace, but a function declaration reads the name and can be
    /// called before the write, so the earlier strings may still be seen.
    Unsettle,
    /// The new value may be the old one.
    Keep,
    /// The new value is made from the old one, which may not stay as it was.
    Change,
    /// The write may not run, or something reads the name before it.
    Maybe,
}

pub(super) enum Source<'a> {
    Declared(NodeId),
    /// The right side of an assignment; `++`, `+=`, destructuring and a loop
    /// head give none.
    Written(Option<&'a Expression<'a>>),
}

/// The strings read so far, of whatever shape a way of reading gives.
pub(super) trait Strings: Default {
    fn add(&mut self, other: Self);
    fn uncertain(&mut self);
}

impl<'a> Resolver<'_, 'a> {
    /// Reads each source of `symbol` in order, and says whether a write that
    /// may not run is among those that are left.
    pub(super) fn in_order<T: Strings>(
        &mut self,
        symbol: SymbolId,
        mut read: impl FnMut(&mut Self, Source<'a>) -> T,
    ) -> (T, bool) {
        let writes = self.file.writes(symbol);
        let mut all = T::default();
        for declaration in self.file.semantic().scoping().symbol_declarations(symbol) {
            all.add(read(self, Source::Declared(declaration)));
        }
        let mut maybe = false;
        for write in &writes.assigned {
            match write.effect {
                Effect::Replace => {
                    all = T::default();
                    maybe = false;
                    self.gap = false;
                }
                Effect::Unsettle => all.uncertain(),
                Effect::Change => {
                    all.uncertain();
                    self.gap = true;
                }
                Effect::Maybe => maybe = true,
                Effect::Keep => {}
            }
            all.add(read(self, Source::Written(write.value)));
        }
        (all, maybe)
    }
}

impl Strings for Vec<StaticValue> {
    fn add(&mut self, other: Self) {
        self.extend(other);
    }

    fn uncertain(&mut self) {
        super::origin::at_most(
            self,
            no_mistakes_ts_analysis::playwright_selectors::Certainty::Partial,
        );
    }
}

/// What a write does that always runs, or may not.
pub(super) fn effect(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    write: NodeId,
    always: bool,
) -> Effect {
    if !always {
        return Effect::Maybe;
    }
    let Some((right, direct)) = made_from(semantic, write) else {
        return Effect::Replace;
    };
    let span = right.span();
    if !reads_within(semantic, symbol, span) {
        Effect::Replace
    } else if direct && gives(semantic, symbol, right) {
        Effect::Keep
    } else {
        Effect::Change
    }
}

/// Whether the write is in a function inside the name's scope, so that it can
/// run after every write that stands below it.
pub(super) fn in_function(semantic: &Semantic<'_>, symbol: SymbolId, write: NodeId) -> bool {
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let scope = scoping.get_node_id(scoping.symbol_scope_id(symbol));
    let mut node = write;
    loop {
        node = nodes.parent_id(node);
        match nodes.kind(node) {
            _ if node == scope => return false,
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return true,
            AstKind::Program(_) => return false,
            _ => {}
        }
    }
}

/// The expression a write takes its value from, and whether it is assigned as
/// it is. `+=` and `++` always change the value.
fn made_from<'a>(semantic: &Semantic<'a>, write: NodeId) -> Option<(&'a Expression<'a>, bool)> {
    let nodes = semantic.nodes();
    let mut node = write;
    loop {
        node = nodes.parent_id(node);
        match nodes.kind(node) {
            AstKind::AssignmentExpression(assignment) => {
                let direct = matches!(
                    assignment.left,
                    AssignmentTarget::AssignmentTargetIdentifier(_)
                );
                return (assignment.operator == AssignmentOperator::Assign)
                    .then_some((&assignment.right, direct));
            }
            AstKind::ForOfStatement(head) => return Some((&head.right, false)),
            AstKind::ForInStatement(head) => return Some((&head.right, false)),
            AstKind::UpdateExpression(_) | AstKind::ExpressionStatement(_) => return None,
            _ => {}
        }
    }
}

fn reads_within(semantic: &Semantic<'_>, symbol: SymbolId, span: Span) -> bool {
    semantic.symbol_references(symbol).any(|reference| {
        let read = semantic.nodes().kind(reference.node_id()).span();
        reference.is_read() && span.start <= read.start && read.end <= span.end
    })
}

/// Whether the name itself is one of the expression's results.
fn gives(semantic: &Semantic<'_>, symbol: SymbolId, expression: &Expression<'_>) -> bool {
    match unwrap(expression) {
        Expression::Identifier(identifier) => identifier
            .reference_id
            .get()
            .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
            .is_some_and(|found| found == symbol),
        Expression::LogicalExpression(logical) => {
            gives(semantic, symbol, &logical.left) || gives(semantic, symbol, &logical.right)
        }
        Expression::ConditionalExpression(choice) => {
            gives(semantic, symbol, &choice.consequent)
                || gives(semantic, symbol, &choice.alternate)
        }
        _ => false,
    }
}
