use super::scope::invalidate_mutations;
use super::sections::{merge, Flow};
use super::types::{Binding, Scope, UsingScope};
use super::walk::Collector;
use tree_sitter::Node;

// A block executes sequentially. Only bindings present on entry can escape.
pub(super) fn project(scope: &mut Scope, inner: &Scope) {
    scope.retain(|name, value| {
        if let Some(updated) = inner.get(name) {
            value.clone_from(updated);
            true
        } else {
            false
        }
    });
}

pub(super) fn join(scope: &mut Scope, other: &Scope) {
    scope.retain(|name, proof| {
        let Some(next) = other.get(name) else {
            return false;
        };
        if proof == next {
            return true;
        }
        let (Binding::Command(left), Binding::Command(right)) = (&mut proof.binding, &next.binding)
        else {
            return false;
        };
        if left.creation != right.creation
            || left.has_connection != right.has_connection
            || left.transaction_valid != right.transaction_valid
        {
            return false;
        }
        // None is an executable dynamic alternative, even beside known SQL.
        for sql in &right.sql {
            if !left.sql.contains(sql) {
                left.sql.push(sql.clone());
            }
        }
        true
    });
}

impl Collector<'_> {
    pub(super) fn walk_choice(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        scope: &mut Scope,
    ) {
        if let Some(next) = self.choice(node, usings, scope.clone()).next {
            *scope = next;
        }
    }

    pub(super) fn choice(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        mut entry: Scope,
    ) -> Flow {
        let scope = &mut entry;
        let mut arms = Vec::new();
        let mut exhaustive = false;
        let mut finally = None;
        match node.kind() {
            "if_statement" | "conditional_expression" => {
                if let Some(cond) = node.child_by_field_name("condition") {
                    self.walk_expr(cond, usings, scope);
                }
                arms.extend(node.child_by_field_name("consequence"));
                arms.extend(node.child_by_field_name("alternative"));
                exhaustive = arms.len() == 2;
            }
            "try_statement" => {
                exhaustive = true;
                for child in node.named_children(&mut node.walk()) {
                    match child.kind() {
                        "finally_clause" => finally = child.named_child(0),
                        "block" | "catch_clause" => arms.push(child),
                        _ => {}
                    }
                }
            }
            _ => {
                let body = node.child_by_field_name("body").unwrap_or(node);
                for child in node.named_children(&mut node.walk()) {
                    if child != body && child.kind() != "switch_expression_arm" {
                        self.walk_expr(child, usings, scope);
                    }
                }
                for arm in body.named_children(&mut body.walk()) {
                    if matches!(arm.kind(), "switch_section" | "switch_expression_arm") {
                        exhaustive |= arm
                            .child(0)
                            .is_some_and(|first| matches!(first.kind(), "default" | "discard"));
                        // An empty label shares the next body, including default.
                        if arm.kind() != "switch_section"
                            || arm
                                .named_children(&mut arm.walk())
                                .any(|child| super::walk::action(child.kind()).is_some())
                        {
                            arms.push(arm);
                        }
                    }
                }
            }
        }
        let mut result = Flow::default();
        if !exhaustive {
            result.next = Some(scope.clone());
        }
        for arm in arms {
            let mut branch = scope.clone();
            if arm.kind() == "catch_clause" {
                if let Some(body) = node.child_by_field_name("body") {
                    invalidate_mutations(body, self.state.source, &mut branch);
                }
            }
            let exit = self.walk_element(arm, usings, branch);
            merge(&mut result.next, exit.next);
            merge(&mut result.breaks, exit.breaks);
            merge(&mut result.continues, exit.continues);
        }
        if node.kind() == "switch_statement" {
            merge(&mut result.next, result.breaks.take());
        }
        if let Some(block) = finally {
            // Calls in finally can also run after a partial write or a return.
            invalidate_mutations(node, self.state.source, scope);
            let cleanup = self.walk_element(block, usings, scope.clone());
            if cleanup.next.is_none() {
                return Flow::default();
            }
            // Apply cleanup writes to each continuation separately. The calls
            // have already been collected once with the exceptional entry.
            for state in result
                .next
                .iter_mut()
                .chain(&mut result.breaks)
                .chain(&mut result.continues)
            {
                let mut cleanup_collector = Collector::new(self.state.source);
                cleanup_collector.conditional_ranges = self.conditional_ranges.clone();
                cleanup_collector.walk_stmt(block, usings, state);
            }
        }
        result.scoped(scope)
    }
}
