//! What one declaration, scope exit or call does to a candidate handle.
use super::flow::{Analyzer, ExitStates, FlowState};
use super::handle_syntax::{property, DISPOSE};
use super::sql::{parse, sql_steps, SqlStep};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Statement, VariableDeclarator};

enum Operation {
    Query,
    Rollback,
    Commit,
    Dispose,
}

impl Analyzer<'_> {
    pub(super) fn bind_handle(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        state: &mut FlowState,
    ) {
        let Some(mode) = self.handles.as_ref() else {
            return;
        };
        let handles = mode.handles;
        let mut bindings = Vec::new();
        no_mistakes_ts_facts::ast::for_each_bound_identifier(&declarator.id, &mut |id| {
            bindings.push((id.name.to_string(), id.span.start));
        });
        for (name, start) in bindings {
            if handles.by_binding.contains_key(&start) {
                let Some(id) = self.lookup_binding(&name) else {
                    continue;
                };
                state.apply_tx_begin(id);
                if let Some(mode) = self.handles.as_mut() {
                    mode.ids.insert(id, start);
                }
            } else if let Some(handle) = handles.aliases.get(&start) {
                // An alias stands for the same connection as its handle.
                let id = self.handles.as_ref().and_then(|mode| {
                    mode.ids
                        .iter()
                        .filter(|(_, h)| *h == handle)
                        .map(|(id, _)| *id)
                        .max()
                });
                if let (Some(id), Some(scope)) = (id, self.scopes.last_mut()) {
                    scope.insert(name, id);
                }
            }
        }
    }

    /// Scope exit disposes `using` and `await using` handles on every path.
    pub(super) fn dispose_handles(&mut self, stmts: &[Statement<'_>], exits: &mut ExitStates) {
        if !self
            .handles
            .as_ref()
            .is_some_and(|mode| mode.dispose_rolls_back)
        {
            return;
        }
        for stmt in stmts {
            let Statement::VariableDeclaration(declaration) = stmt else {
                continue;
            };
            if !declaration.kind.is_using() {
                continue;
            }
            for declarator in &declaration.declarations {
                let BindingPattern::BindingIdentifier(binding) = &declarator.id else {
                    continue;
                };
                if let Some(id) = self.lookup_binding(binding.name.as_str()) {
                    exits.for_each_state(|state| state.apply_tx_rollback(id));
                }
            }
        }
    }

    fn handle_operation(&self, call: &CallExpression<'_>) -> Option<(u32, Operation)> {
        let mode = self.handles.as_ref()?;
        let handle = |expr: &Expression<'_>| {
            let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
                return None;
            };
            self.lookup_binding(id.name.as_str())
                .filter(|id| mode.ids.contains_key(id))
        };
        let callee = unwrap_ts_wrappers(&call.callee);
        if let Some(id) = handle(callee) {
            return Some((id, Operation::Query));
        }
        let member = callee.as_member_expression()?;
        let name = property(member)?;
        if let Some(id) = handle(member.object()) {
            let operation = match name.as_ref() {
                "query" => Operation::Query,
                "rollback" => Operation::Rollback,
                "commit" => Operation::Commit,
                DISPOSE => Operation::Dispose,
                _ => return None,
            };
            return Some((id, operation));
        }
        let client = unwrap_ts_wrappers(member.object()).as_member_expression()?;
        (name == "query")
            .then(|| handle(client.object()))
            .flatten()
            .map(|id| (id, Operation::Query))
    }

    /// Apply a call made on a handle and return the handle's binding id. SQL on
    /// a recorded executor call is applied by the caller.
    pub(super) fn apply_handle_call(
        &mut self,
        call: &CallExpression<'_>,
        state: &mut FlowState,
    ) -> Option<u32> {
        let (id, operation) = self.handle_operation(call)?;
        let dispose_rolls_back = self.handles.as_ref()?.dispose_rolls_back;
        let readable = match operation {
            Operation::Query => {
                let recorded = self.call_map.get(&(call.span.start, call.span.end));
                match recorded {
                    Some(fact) if !fact.variants.is_empty() => fact
                        .variants
                        .iter()
                        .all(|variant| parse(&variant.sql_text).is_some()),
                    Some(fact) => fact.sql_text.as_deref().and_then(parse).is_some(),
                    None => apply_literal_sql(call, id, state),
                }
            }
            Operation::Rollback => {
                state.apply_tx_rollback(id);
                true
            }
            Operation::Commit => {
                state.apply_tx_commit(id);
                true
            }
            Operation::Dispose => {
                if dispose_rolls_back {
                    state.apply_tx_rollback(id);
                }
                dispose_rolls_back
            }
        };
        if let Some(mode) = self.handles.as_mut().filter(|_| !readable) {
            mode.unproven.extend(mode.ids.get(&id).copied());
        }
        Some(id)
    }
}

/// Apply the transaction statements of a literal argument to a call that is not
/// a recorded executor call. False when the SQL cannot be read.
fn apply_literal_sql(call: &CallExpression<'_>, id: u32, state: &mut FlowState) -> bool {
    let argument = crate::embedded::member_query_text(call)
        .or_else(|| crate::embedded::first_call_argument(call));
    let sql = match argument.map(unwrap_ts_wrappers) {
        Some(Expression::StringLiteral(literal)) => {
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned()
        }
        Some(Expression::TemplateLiteral(template)) if template.expressions.is_empty() => {
            no_mistakes_ts_facts::ast::template_literal_text(template, "")
        }
        _ => return false,
    };
    if parse(&sql).is_none() {
        return false;
    }
    for step in sql_steps(&sql) {
        match step {
            SqlStep::Begin => state.apply_tx_begin(id),
            SqlStep::Rollback => state.apply_tx_rollback(id),
            SqlStep::Commit => state.apply_tx_commit(id),
            SqlStep::Write(_) | SqlStep::Unanalyzable(..) => {}
        }
    }
    true
}
