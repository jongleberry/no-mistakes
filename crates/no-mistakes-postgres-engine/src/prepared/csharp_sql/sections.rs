use super::{
    branches::{join, project},
    types::{Scope, UsingScope},
    walk::Collector,
};
use tree_sitter::Node;
impl Collector<'_> {
    pub(super) fn section(
        &mut self,
        node: Node<'_>,
        usings: &UsingScope,
        scope: &mut Scope,
        exits: &mut Vec<Scope>,
    ) -> bool {
        for child in node.named_children(&mut node.walk()) {
            match child.kind() {
                "break_statement" => {
                    exits.push(scope.clone());
                    return false;
                }
                "block" => {
                    let mut local = scope.clone();
                    if !self.section(child, usings, &mut local, exits) {
                        return false;
                    }
                    project(scope, &local);
                }
                "if_statement" if contains_break(child) => {
                    if let Some(test) = child.child_by_field_name("condition") {
                        self.walk_expr(test, usings, scope);
                    }
                    let mut yes = scope.clone();
                    let mut no = scope.clone();
                    let a = self.arm(
                        child.child_by_field_name("consequence"),
                        usings,
                        &mut yes,
                        exits,
                    );
                    let b = self.arm(
                        child.child_by_field_name("alternative"),
                        usings,
                        &mut no,
                        exits,
                    );
                    match (a, b) {
                        (false, false) => return false,
                        (true, true) => {
                            join(&mut yes, &no);
                            project(scope, &yes);
                        }
                        _ => project(scope, if a { &yes } else { &no }),
                    }
                }
                _ => self.walk_stmt(child, &mut usings.clone(), scope),
            }
        }
        true
    }

    fn arm(
        &mut self,
        node: Option<Node<'_>>,
        usings: &UsingScope,
        scope: &mut Scope,
        exits: &mut Vec<Scope>,
    ) -> bool {
        let Some(node) = node else { return true };
        match node.kind() {
            "block" => self.section(node, usings, scope, exits),
            "break_statement" => {
                exits.push(scope.clone());
                false
            }
            _ => {
                self.walk_stmt(node, &mut usings.clone(), scope);
                true
            }
        }
    }
}

fn contains_break(node: Node<'_>) -> bool {
    if matches!(
        node.kind(),
        "for_statement"
            | "foreach_statement"
            | "while_statement"
            | "do_statement"
            | "switch_statement"
            | "switch_expression"
            | "lambda_expression"
            | "anonymous_method_expression"
            | "local_function_statement"
    ) {
        return false;
    }
    let mut cursor = node.walk();
    node.kind() == "break_statement" || node.named_children(&mut cursor).any(contains_break)
}
