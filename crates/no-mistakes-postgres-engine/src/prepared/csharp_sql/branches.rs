use super::scope::{invalidate_mutations, retain_unchanged};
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

fn join(scope: &mut Scope, other: &Scope) {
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
        if left.sql.is_empty() || right.sql.is_empty() {
            left.sql.clear();
        } else {
            for sql in &right.sql {
                if !left.sql.contains(sql) {
                    left.sql.push(sql.clone());
                }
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
                        arms.push(arm);
                    }
                }
            }
        }
        let mut merged: Option<Scope> = None;
        for arm in arms {
            let mut branch = scope.clone();
            if arm.kind() == "catch_clause" {
                invalidate_mutations(node, self.state.source, &mut branch);
            }
            if matches!(arm.kind(), "switch_section" | "catch_clause") {
                let mut exits = Vec::new();
                for child in arm.named_children(&mut arm.walk()) {
                    self.walk_stmt(child, usings, &mut branch);
                    if child.kind() == "break_statement" {
                        break;
                    }
                    if child.kind() == "if_statement"
                        && child
                            .child_by_field_name("consequence")
                            .is_some_and(|n| n.kind() == "break_statement")
                    {
                        exits.push(branch.clone());
                    } else if contains_break(child) {
                        let mut unknown = branch.clone();
                        invalidate_mutations(arm, self.state.source, &mut unknown);
                        exits.push(unknown);
                    }
                }
                for mut exit in exits.into_iter().rev() {
                    join(&mut exit, &branch);
                    branch = exit;
                }
            } else {
                self.walk_stmt(arm, usings, &mut branch);
            }
            if let Some(previous) = &mut merged {
                join(previous, &branch);
            } else {
                merged = Some(branch);
            }
        }
        if let Some(result) = merged {
            if exhaustive {
                project(scope, &result);
            } else {
                retain_unchanged(scope, &result);
            }
        }
        if let Some(block) = finally {
            // An exception can enter finally before the last assignment.
            invalidate_mutations(node, self.state.source, scope);
            self.walk_stmt(block, usings, scope);
        }
    }
}

fn contains_break(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    node.kind() == "break_statement" || node.named_children(&mut cursor).any(contains_break)
}
