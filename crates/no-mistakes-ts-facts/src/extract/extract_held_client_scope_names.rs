use crate::fx::FxHashSet;
use oxc_ast::ast::Statement;

// Names declared with `let`/`const` inside a nested block are invisible from the
// enclosing statement list. Resolving such a name there can bind it to an outer
// same-named declaration instead, so callers must treat the resolution as
// unreliable. `var` declarators hoist to the function scope and stay visible.
pub(super) fn nested_block_bindings(statements: &[Statement<'_>]) -> FxHashSet<String> {
    let mut out = FxHashSet::default();
    for stmt in statements {
        collect_nested(stmt, &mut out);
    }
    out
}

fn collect_nested(stmt: &Statement<'_>, out: &mut FxHashSet<String>) {
    use oxc_ast::ast::Statement;
    match stmt {
        Statement::BlockStatement(block) => {
            for inner in &block.body {
                collect_names(inner, out);
                collect_nested(inner, out);
            }
        }
        Statement::IfStatement(branch) => {
            collect_nested(&branch.consequent, out);
            if let Some(alternate) = &branch.alternate {
                collect_nested(alternate, out);
            }
        }
        Statement::TryStatement(try_stmt) => {
            for inner in &try_stmt.block.body {
                collect_names(inner, out);
                collect_nested(inner, out);
            }
            if let Some(handler) = &try_stmt.handler {
                if let Some(param) = &handler.param {
                    for id in param.pattern.get_binding_identifiers() {
                        out.insert(id.name.to_string());
                    }
                }
                for inner in &handler.body.body {
                    collect_names(inner, out);
                    collect_nested(inner, out);
                }
            }
            if let Some(finalizer) = &try_stmt.finalizer {
                for inner in &finalizer.body {
                    collect_names(inner, out);
                    collect_nested(inner, out);
                }
            }
        }
        Statement::SwitchStatement(switch) => {
            for case in &switch.cases {
                for inner in &case.consequent {
                    collect_names(inner, out);
                    collect_nested(inner, out);
                }
            }
        }
        Statement::LabeledStatement(labeled) => collect_nested(&labeled.body, out),
        Statement::WhileStatement(while_stmt) => collect_nested(&while_stmt.body, out),
        Statement::DoWhileStatement(do_stmt) => collect_nested(&do_stmt.body, out),
        Statement::ForStatement(for_stmt) => {
            if let Some(oxc_ast::ast::ForStatementInit::VariableDeclaration(decl)) = &for_stmt.init
            {
                collect_declaration(decl, out);
            }
            collect_nested(&for_stmt.body, out);
        }
        Statement::ForInStatement(for_in) => {
            if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &for_in.left {
                collect_declaration(decl, out);
            }
            collect_nested(&for_in.body, out);
        }
        Statement::ForOfStatement(for_of) => {
            if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &for_of.left {
                collect_declaration(decl, out);
            }
            collect_nested(&for_of.body, out);
        }
        _ => {}
    }
}

fn collect_names(stmt: &Statement<'_>, out: &mut FxHashSet<String>) {
    match stmt {
        Statement::VariableDeclaration(decl) => collect_declaration(decl, out),
        Statement::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                out.insert(id.name.to_string());
            }
        }
        Statement::ClassDeclaration(class) => {
            if let Some(id) = &class.id {
                out.insert(id.name.to_string());
            }
        }
        _ => {}
    }
}

fn collect_declaration(decl: &oxc_ast::ast::VariableDeclaration<'_>, out: &mut FxHashSet<String>) {
    if decl.kind == oxc_ast::ast::VariableDeclarationKind::Var {
        return;
    }
    for item in &decl.declarations {
        for id in item.id.get_binding_identifiers() {
            out.insert(id.name.to_string());
        }
    }
}

// A name redeclared in a nested block cannot be resolved reliably from the
// enclosing position: the lookup would bind it to the outer declaration
// instead. Such names fall back to name-only matching.
pub(super) fn apply_checkout_scopes(
    checkouts: &mut [super::extract_held_client::HeldClientCheckout],
    statements: &[Statement<'_>],
    before: usize,
    resolved: &crate::fx::FxHashMap<String, Option<usize>>,
) {
    let nested = nested_block_bindings(statements);
    for checkout in &mut checkouts[before..] {
        checkout.client_scopes = checkout
            .client_names
            .iter()
            .map(|name| {
                if nested.contains(name.as_str()) {
                    None
                } else {
                    resolved[name]
                }
            })
            .collect();
    }
}
