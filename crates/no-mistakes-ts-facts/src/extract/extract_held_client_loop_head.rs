use super::{Flow, Hold};
use crate::extract::extract_held_client_flow::lexical_names;
use oxc_ast::ast::{ForStatementInit, ForStatementLeft, Statement, VariableDeclaration};

fn initializer<'a>(stmt: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    let Statement::ForStatement(stmt) = stmt else {
        return None;
    };
    match &stmt.init {
        Some(ForStatementInit::VariableDeclaration(decl)) => Some(decl),
        _ => None,
    }
}

fn target<'a>(stmt: &'a Statement<'a>) -> Option<&'a ForStatementLeft<'a>> {
    match stmt {
        Statement::ForOfStatement(stmt) => Some(&stmt.left),
        Statement::ForInStatement(stmt) => Some(&stmt.left),
        _ => None,
    }
}

pub(super) fn names<'a>(stmt: &'a Statement<'a>) -> Vec<&'a str> {
    let decl = match target(stmt) {
        Some(ForStatementLeft::VariableDeclaration(decl)) => Some(decl.as_ref()),
        _ => initializer(stmt),
    };
    decl.into_iter().flat_map(lexical_names).collect()
}

impl Flow<'_> {
    pub(super) fn initialize_loop(&mut self, stmt: &Statement<'_>, active: &mut Vec<Hold>) {
        if let Some(decl) = initializer(stmt) {
            self.declaration(active, decl);
        }
    }

    // Iteration writes happen only after the iterable yielded a value.
    pub(super) fn iteration_target(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        at: u32,
    ) {
        match target(stmt) {
            Some(ForStatementLeft::VariableDeclaration(decl)) => {
                for item in &decl.declarations {
                    for id in item.id.get_binding_identifiers() {
                        self.bind(active, id.name.as_str(), None, at);
                    }
                }
            }
            Some(ForStatementLeft::AssignmentTargetIdentifier(id)) => {
                self.bind(active, id.name.as_str(), None, at);
            }
            _ => {}
        }
    }
}
