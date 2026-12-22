//! Scoped `const` string, `const` array, and mutation collection for `gh_api_argument_safety`.

use super::argv::ArgToken;
use super::summary::extract::{static_str, unwrap_expr};
use oxc_ast::ast::{
    ArrayExpressionElement, AssignmentTarget, BindingPattern, CallExpression, Expression,
    SimpleAssignmentTarget, Statement, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

const MUTATING_METHODS: &[&str] = &[
    "push", "pop", "shift", "unshift", "splice", "reverse", "sort", "fill", "copyWithin",
];

#[derive(Debug, Clone)]
pub(super) struct ConstArray {
    pub(super) tokens: Vec<ArgToken>,
    pub(super) mutated: bool,
}

#[derive(Default)]
pub(super) struct ConstFacts {
    pub(super) strings: BTreeMap<String, String>,
    pub(super) arrays: BTreeMap<String, ConstArray>,
    pub(super) mutated: BTreeSet<String>,
    pub(super) assigned: BTreeSet<String>,
}

pub(super) type SavedConsts = (BTreeMap<String, String>, BTreeMap<String, ConstArray>);

impl ConstFacts {
    pub(super) fn save_and_shadow(&mut self, names: &std::collections::HashSet<String>) -> SavedConsts {
        let saved = (self.strings.clone(), self.arrays.clone());
        for name in names {
            self.strings.remove(name);
            self.arrays.remove(name);
        }
        saved
    }

    pub(super) fn restore(&mut self, saved: SavedConsts) {
        (self.strings, self.arrays) = saved;
    }
}

pub(super) fn collect_mutated_and_assigned(program: &oxc_ast::ast::Program<'_>) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut visitor = MutationVisitor::default();
    visitor.visit_program(program);
    (visitor.mutated, visitor.assigned)
}

#[derive(Default)]
struct MutationVisitor {
    mutated: BTreeSet<String>,
    assigned: BTreeSet<String>,
}

impl<'a> Visit<'a> for MutationVisitor {
    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'a>) {
        match &expr.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.assigned.insert(id.name.to_string());
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                if let Expression::Identifier(id) = unwrap_expr(&m.object) {
                    self.mutated.insert(id.name.to_string());
                }
            }
            AssignmentTarget::StaticMemberExpression(m) => {
                if let Expression::Identifier(id) = unwrap_expr(&m.object) {
                    if m.property.name == "length" {
                        self.mutated.insert(id.name.to_string());
                    }
                }
            }
            _ => {}
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(m) = unwrap_expr(&call.callee) {
            if MUTATING_METHODS.contains(&m.property.name.as_str()) {
                if let Expression::Identifier(id) = unwrap_expr(&m.object) {
                    self.mutated.insert(id.name.to_string());
                }
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_update_expression(&mut self, expr: &oxc_ast::ast::UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument {
            self.assigned.insert(id.name.to_string());
        }
        walk::walk_update_expression(self, expr);
    }
}

pub(super) fn expr_to_token(expr: &Expression<'_>, strings: &BTreeMap<String, String>) -> ArgToken {
    let expr = unwrap_expr(expr);
    if let Some(s) = static_str(expr) {
        return ArgToken::Static(s);
    }
    match expr {
        Expression::TemplateLiteral(t) => {
            let quasis = t
                .quasis
                .iter()
                .map(|q| {
                    q.value
                        .cooked
                        .as_ref()
                        .and_then(|s| s.as_str())
                        .unwrap_or(q.value.raw.as_str())
                        .to_owned()
                })
                .collect();
            ArgToken::Template { quasis }
        }
        Expression::Identifier(id) => strings
            .get(id.name.as_str())
            .cloned()
            .map_or(ArgToken::Dynamic, ArgToken::Static),
        _ => ArgToken::Dynamic,
    }
}

pub(super) fn extract_array_tokens(
    arr: &oxc_ast::ast::ArrayExpression<'_>,
    facts: &ConstFacts,
) -> Vec<ArgToken> {
    let mut tokens = Vec::with_capacity(arr.elements.len());
    for elem in &arr.elements {
        match elem {
            ArrayExpressionElement::SpreadElement(spread) => {
                if let Expression::Identifier(id) = unwrap_expr(&spread.argument) {
                    if let Some(known) = facts.arrays.get(id.name.as_str()).filter(|a| !a.mutated) {
                        tokens.extend(known.tokens.iter().cloned());
                        continue;
                    }
                }
                tokens.push(ArgToken::Spread);
            }
            ArrayExpressionElement::Elision(_) => tokens.push(ArgToken::Dynamic),
            _ => {
                if let Some(expr) = elem.as_expression() {
                    tokens.push(expr_to_token(expr, &facts.strings));
                } else {
                    tokens.push(ArgToken::Dynamic);
                }
            }
        }
    }
    tokens
}

pub(super) fn record_stmt_consts(stmt: &Statement<'_>, facts: &mut ConstFacts) {
    let Statement::VariableDeclaration(decl) = stmt else { return };
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for d in &decl.declarations {
        let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init) else {
            continue;
        };
        let name = id.name.to_string();
        if facts.assigned.contains(&name) {
            continue;
        }
        if let Some(s) = static_str(init) {
            facts.strings.insert(name, s);
            continue;
        }
        if let Expression::ArrayExpression(arr) = unwrap_expr(init) {
            let tokens = extract_array_tokens(arr, facts);
            let mutated = facts.mutated.contains(&name);
            facts.arrays.insert(name, ConstArray { tokens, mutated });
        }
    }
}

pub(super) fn collect_program_consts(program: &oxc_ast::ast::Program<'_>) -> ConstFacts {
    let (mutated, assigned) = collect_mutated_and_assigned(program);
    let mut facts = ConstFacts {
        mutated,
        assigned,
        ..Default::default()
    };
    for stmt in &program.body {
        record_stmt_consts(stmt, &mut facts);
    }
    facts
}
