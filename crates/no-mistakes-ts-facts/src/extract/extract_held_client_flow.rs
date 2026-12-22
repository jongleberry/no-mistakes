use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_binding::invalidate_expression_writes;
use super::extract_held_client_flow_exits::{Exit, Exits};
pub(super) use super::extract_held_client_guard_syntax::{lexical_names, statement_locals};
use super::extract_held_client_hold::{close_name, extend, flush, initialized_guard_read, Hold};
use super::extract_held_client_release::{release_point, ReleaseHelpers};
use crate::extract::CallableId;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Statement, VariableDeclaration};
use oxc_span::GetSpan;

pub(super) struct Flow<'a> {
    pub(super) checkout_methods: &'a [String],
    pub(super) factory_end_groups: &'a [std::sync::Arc<[String]>],
    pub(super) scope_ids: (u32, u32),
    pub(super) owner: Option<CallableId>,
    pub(super) out: &'a mut Vec<HeldClientCheckout>,
    pub(super) bindings: super::extract_held_client_block_scopes::Bindings,
    pub(super) back_edges: &'a mut super::extract_held_client_promise_join::BackEdges,
    pub(super) seen: &'a mut FxHashSet<usize>,
    pub(super) track_throws: bool,
    pub(super) replaying_finalizer: bool,
    pub(super) replaying_loop: bool,
    pub(super) nonthrowing_releases: FxHashSet<u32>,
    pub(super) object_constants: FxHashSet<String>,
    pub(super) write_counts: FxHashMap<String, u32>,
}

impl Flow<'_> {
    pub(super) fn statements(
        &mut self,
        statements: &[Statement<'_>],
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        self.seen.insert(statements.as_ptr() as usize);
        let helpers = ReleaseHelpers::new(statements);
        for stmt in statements {
            if let Some((name, may_throw, release)) = helpers.released_client(stmt) {
                if may_throw && self.track_throws {
                    exits.add(Exit::Throw, active, stmt.span().start);
                }
                extend(active, stmt.span().end);
                self.release_writes(active, name, release);
                close_name(active, name, stmt.span().end, self.owner, self.out);
                continue;
            }
            if !self.statement(stmt, active, exits) {
                active.clear();
                return false;
            }
        }
        flush(active, self.owner, self.out);
        true
    }

    pub(super) fn one(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let normal = self.statement(stmt, active, exits);
        flush(active, self.owner, self.out);
        normal
    }

    pub(super) fn statement(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        if let Some((name, call)) = release_point(stmt) {
            if self.nonthrowing_releases.contains(&call.span.start) {
                extend(active, stmt.span().end);
                return true;
            }
            let at = if self.release_arguments(active, name, call, exits) {
                extend(active, stmt.span().end);
                call.span.end - 1
            } else {
                stmt.span().start
            };
            close_name(active, name, at, self.owner, self.out);
            // Only the receiver's checkout is discharged if this call throws.
            if self.track_throws && !active.is_empty() {
                exits.add(Exit::Throw, active, call.span.end);
            }
            return true;
        }
        if self.try_factory_end(stmt, active, exits) {
            return true;
        }
        let initialized_guard = matches!(stmt, Statement::IfStatement(branch) if initialized_guard_read(&branch.test, active));
        if self.track_throws && !initialized_guard && may_throw(stmt) {
            exits.add(Exit::Throw, active, stmt.span().start);
        }
        match stmt {
            Statement::VariableDeclaration(decl) => {
                self.declaration(active, decl, exits);
            }
            Statement::ExpressionStatement(expr) => {
                extend(active, stmt.span().end);
                invalidate_expression_writes(&mut self.write_counts, active, &expr.expression);
                self.apply_assignment(active, &expr.expression, stmt.span().end, None);
            }
            Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::BreakStatement(_)
            | Statement::ContinueStatement(_) => {
                extend(active, stmt.span().end);
                if let Statement::ThrowStatement(thrown) = stmt {
                    invalidate_expression_writes(&mut self.write_counts, active, &thrown.argument);
                }
                flush(active, self.owner, self.out);
                exits.add(Exit::from_statement(stmt), active, stmt.span().end);
                active.clear();
                return false;
            }
            Statement::BlockStatement(block) => return self.list(&block.body, active, exits),
            Statement::IfStatement(_)
            | Statement::TryStatement(_)
            | Statement::SwitchStatement(_)
            | Statement::LabeledStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_) => return self.control(stmt, active, exits, None),
            _ => {}
        }
        true
    }

    pub(super) fn declaration(
        &mut self,
        active: &mut Vec<Hold>,
        decl: &VariableDeclaration<'_>,
        exits: &mut Exits,
    ) {
        let scoped = decl.kind.is_using();
        for (index, item) in decl.declarations.iter().enumerate() {
            if index > 0 && self.track_throws && declarator_may_throw(item) {
                exits.add(Exit::Throw, active, item.span.start);
            }
            let end = item.span.end;
            if let Some(init) = &item.init {
                if decl.kind.is_const()
                    && matches!(
                        crate::syntax_helpers::unwrap_ts_wrappers(init),
                        oxc_ast::ast::Expression::ObjectExpression(_)
                    )
                {
                    if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &item.id {
                        self.object_constants.insert(id.name.to_string());
                    }
                }
                self.bind_declaration(&item.id, init, active, exits, end, scoped);
            } else {
                extend(active, end);
            }
        }
    }
}

fn declarator_may_throw(item: &oxc_ast::ast::VariableDeclarator<'_>) -> bool {
    let Some(init) = &item.init else {
        return false;
    };
    !matches!(&item.id, oxc_ast::ast::BindingPattern::BindingIdentifier(_))
        || !crate::syntax_helpers::unwrap_ts_wrappers(init).is_literal()
}

pub(super) fn may_throw(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ClassDeclaration(class) => {
            super::extract_held_client_class::eager_evaluation_may_throw(class)
        }
        Statement::VariableDeclaration(decl) => decl.declarations.iter().any(|d| d.init.is_some()),
        Statement::ReturnStatement(ret) => ret.argument.is_some(),
        Statement::ExpressionStatement(_)
        | Statement::IfStatement(_)
        | Statement::SwitchStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::ForOfStatement(_)
        | Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_) => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "extract_held_client_flow_tests.rs"]
mod flow_tests;

include!("extract_held_client_release_arguments.rs");
