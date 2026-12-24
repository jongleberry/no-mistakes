use super::super::literal_sql::CallCollector;
use super::scope::invalidate_mutations;
use super::sections::Flow;
use super::types::{Scope, UsingScope};
use tree_sitter::Node;

pub(super) struct Collector<'a> {
    pub(super) state: CallCollector<'a>,
    pub(super) uncertain: super::fallback::Writes,
    pub(super) conditional_ranges: Vec<std::ops::Range<usize>>,
}

pub(super) enum Action {
    Sequence,
    Break,
    Continue,
    Exit,
    Yield,
    Loop,
    Choice,
    Local,
    Eval,
    Declare,
    Skip,
    Unknown,
}

// Each grammar statement has an explicit transfer. None is reserved for
// non-statement children such as the expression in a lock header.
pub(super) fn action(kind: &str) -> Option<Action> {
    Some(match kind {
        "block"
        | "checked_statement"
        | "using_statement"
        | "lock_statement"
        | "local_declaration_statement" => Action::Sequence,
        "break_statement" => Action::Break,
        "continue_statement" => Action::Continue,
        "return_statement" | "throw_statement" => Action::Exit,
        "yield_statement" => Action::Yield,
        "do_statement" | "for_statement" | "foreach_statement" | "while_statement" => Action::Loop,
        "if_statement" | "switch_statement" | "try_statement" => Action::Choice,
        "local_function_statement" => Action::Local,
        "expression_statement" | "empty_statement" => Action::Eval,
        "fixed_statement" | "goto_statement" | "labeled_statement" | "preproc_if"
        | "unsafe_statement" => Action::Unknown,
        _ => return None,
    })
}

// Only statement actions can invalidate a method. Modifiers, types and
// declaration metadata are not executable, even when the grammar grows.
pub(super) fn element(kind: &str) -> Action {
    if let Some(transfer) = action(kind) {
        return transfer;
    }
    match kind {
        "switch_section" | "catch_clause" | "global_statement" => Action::Sequence,
        "variable_declaration" => Action::Declare,
        "identifier"
        | "generic_name"
        | "this"
        | "base"
        | "interpolated_string_expression"
        | "catch_filter_clause"
        | "when_clause"
        | "switch_expression_arm"
        | "arrow_expression_clause" => Action::Eval,
        k if k.ends_with("_expression") || k.ends_with("_literal") => Action::Eval,
        _ => Action::Skip,
    }
}

impl Collector<'_> {
    pub(super) fn walk_stmt(&mut self, node: Node<'_>, usings: &mut UsingScope, scope: &mut Scope) {
        if let Some(next) = self.walk_element(node, usings, scope.clone()).next {
            *scope = next;
        }
    }

    pub(super) fn walk_element(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        mut state: Scope,
    ) -> Flow {
        let transfer = element(node.kind());
        match transfer {
            Action::Skip => {}
            Action::Declare => self.walk_var_decl(node, usings, &mut state),
            Action::Break => {
                return Flow {
                    breaks: Some(state),
                    ..Flow::default()
                }
            }
            Action::Continue => {
                return Flow {
                    continues: Some(state),
                    ..Flow::default()
                }
            }
            Action::Exit | Action::Yield => {
                self.walk_expr(node, usings, &mut state);
                if matches!(transfer, Action::Exit)
                    || node.children(&mut node.walk()).any(|c| c.kind() == "break")
                {
                    return Flow::default();
                }
            }
            Action::Sequence => return self.sequence(node, usings, state),
            Action::Choice => return self.choice(node, usings, state),
            Action::Loop => return self.walk_loop(node, usings, state),
            Action::Local => {
                invalidate_mutations(node, self.state.source, &mut state);
                let mut fn_scope = state.clone();
                fn_scope
                    .retain(|_, entry| matches!(entry.binding, super::types::Binding::Connection));
                self.bind_parameters(node, usings, &mut fn_scope);
                self.walk_function_body(node, usings, &mut fn_scope);
            }
            Action::Eval => self.walk_expr(node, usings, &mut state),
            Action::Unknown => {
                self.uncertain.record(node, self.state.source, &state);
                self.uncertain.invalidate(&mut state);
                self.walk_expr(node, usings, &mut state.clone());
            }
        }
        Flow::through(state)
    }
}
