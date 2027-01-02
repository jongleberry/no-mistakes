//! Drop closed-domain rows a dominating literal guard proves cannot reach a
//! call: an equality test's own arms, the survivors of an early exit, or a
//! switch case label. Domain bindings are immutable by construction, so a row
//! excluded on every path to the call can never be the expanded member.
use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, Statement, UnaryOperator};
use oxc_ast_visit::Visit;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DomainGuard {
    pub(super) domain: u32,
    pub(super) key: String,
    pub(super) literals: Vec<String>,
    /// True: only rows equal to the literal survive. False: they are dropped.
    pub(super) include: bool,
    /// A surviving key check proves only the tested projection at runtime.
    pub(super) runtime_proof: bool,
}

impl DomainGuard {
    pub(super) fn accepts(&self, value: Option<&String>) -> bool {
        value.is_some_and(|v| self.literals.contains(v)) == self.include
    }
}

impl<'ast> ScopeVisitor<'ast> {
    /// The row constraint a simple literal equality test imposes on the paths
    /// where its truth value is `positive`. Compound or opaque tests prove
    /// nothing and keep every member.
    pub(super) fn domain_guard(
        &self,
        test: &Expression<'_>,
        positive: bool,
    ) -> Option<DomainGuard> {
        let (subject, literal, include) = guard_comparison(test, positive)?;
        let (domain, key) = self.domain_target(subject)?;
        Some(DomainGuard {
            domain,
            key,
            literals: vec![literal],
            include,
            runtime_proof: false,
        })
    }

    pub(super) fn push_domain_guard(&mut self, guard: &Option<DomainGuard>) {
        if let Some(guard) = guard {
            self.literal_objects
                .closed
                .domains
                .domain_guards
                .push(guard.clone());
        }
    }
    pub(super) fn pop_domain_guard(&mut self, guard: &Option<DomainGuard>) {
        if guard.is_some() {
            self.literal_objects.closed.domains.domain_guards.pop();
        }
    }

    pub(super) fn walk_with_guards(
        &mut self,
        guards: &[DomainGuard],
        walk: impl FnOnce(&mut Self),
    ) {
        for guard in guards {
            self.literal_objects
                .closed
                .domains
                .domain_guards
                .push(guard.clone());
        }
        walk(self);
        for _ in guards {
            self.literal_objects.closed.domains.domain_guards.pop();
        }
    }

    /// Walk one statement list, narrowing later statements by the survivors
    /// of each early exit. Guards stay sound past the list's own end only
    /// for `return`/`throw`, so the stack is restored conservatively instead.
    pub(super) fn walk_guarded_statements(&mut self, statements: &[Statement<'ast>]) {
        let depth = self.literal_objects.closed.domains.domain_guards.len();
        let narrowing = self.key_narrowing_checkpoint();
        let mut fresh = None;
        for statement in statements {
            fresh = self.note_adjacent_append(statement, fresh);
            self.visit_statement(statement);
            self.note_early_exit(statement);
            self.note_key_narrowing(statement);
        }
        self.literal_objects
            .closed
            .domains
            .domain_guards
            .truncate(depth);
        self.restore_key_narrowing(narrowing);
    }

    /// After `if (test) exit`, only paths falsifying the test continue; an
    /// exiting alternate proves the survivors affirmed it instead.
    fn note_early_exit(&mut self, statement: &Statement<'_>) {
        let Statement::IfStatement(if_statement) = statement else {
            return;
        };
        // When both arms exit the rest of the list is dead, and dead code
        // keeps the complete domain rather than an arbitrary survivor set.
        let consequent_exits = arm_exits(&if_statement.consequent);
        let alternate_exits = if_statement.alternate.as_ref().is_some_and(arm_exits);
        let positive = match (consequent_exits, alternate_exits) {
            (true, false) => false,
            (false, true) => true,
            _ => return,
        };
        if let Some((subject, literal, include)) = guard_comparison(&if_statement.test, positive) {
            let guards = self
                .domain_targets(subject)
                .into_iter()
                .map(|(domain, key)| DomainGuard {
                    domain,
                    key,
                    literals: vec![literal.clone()],
                    include,
                    runtime_proof: false,
                });
            self.literal_objects
                .closed
                .domains
                .domain_guards
                .extend(guards);
        }
    }
}

fn guard_comparison<'a, 'b>(
    test: &'a Expression<'b>,
    positive: bool,
) -> Option<(&'a Expression<'b>, String, bool)> {
    let test = unwrap_ts_wrappers(test);
    if let Expression::UnaryExpression(unary) = test {
        if unary.operator == UnaryOperator::LogicalNot {
            return guard_comparison(&unary.argument, !positive);
        }
        return None;
    }
    let Expression::BinaryExpression(binary) = test else {
        return None;
    };
    let equality = match binary.operator {
        BinaryOperator::StrictEquality => true,
        BinaryOperator::StrictInequality => false,
        _ => return None,
    };
    let (subject, literal) = literal_comparison(&binary.left, &binary.right)?;
    Some((subject, literal, equality == positive))
}

fn literal_comparison<'a, 'b>(
    left: &'a Expression<'b>,
    right: &'a Expression<'b>,
) -> Option<(&'a Expression<'b>, String)> {
    match (string(left), string(right)) {
        (None, Some(literal)) => Some((left, literal)),
        (Some(literal), None) => Some((right, literal)),
        _ => None,
    }
}

// Compare cooked values with domain rows. Lone surrogates cannot be represented
// in a Rust String, so skip narrowing instead of comparing legacy markers.
pub(super) fn string(expression: &Expression<'_>) -> Option<String> {
    if let Expression::StringLiteral(value) = unwrap_ts_wrappers(expression) {
        Some(value.value.as_str()?.to_owned())
    } else {
        None
    }
}

/// Control cannot pass a statement that definitely exits; everything after
/// the first one in a statement list is dead, so one member is enough.
pub(super) fn statements_exit(statements: &[Statement<'_>]) -> bool {
    statements.iter().any(arm_exits)
}

pub(super) fn arm_exits(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => true,
        Statement::BlockStatement(block) => statements_exit(&block.body),
        Statement::IfStatement(if_statement) => {
            arm_exits(&if_statement.consequent)
                && if_statement.alternate.as_ref().is_some_and(arm_exits)
        }
        _ => false,
    }
}
