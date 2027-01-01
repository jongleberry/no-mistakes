//! Fragment assignments to exported mutable bindings, collected program-wide.

use super::{may_be_fragment, ExportedConstant, RecoveredSql};
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::Program;

#[path = "assignments/defaults.rs"]
mod defaults;
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

struct Scan<'v, 's> {
    visitor: &'v mut ScopeVisitor<'s>,
    entries: Vec<(String, u32)>,
    /// The lexical scopes enclosing the position being walked, module scope
    /// first. An assignment target bound in any scope above the module's is
    /// a local shadow: it cannot reach the exported binding, so it must not
    /// mark the export.
    scopes: Vec<std::collections::HashSet<String>>,
}

impl Scan<'_, '_> {
    fn shadowed(&self, name: &str) -> bool {
        self.scopes[1..].iter().any(|scope| scope.contains(name))
    }

    fn bind(&mut self, pattern: &oxc_ast::ast::BindingPattern<'_>) {
        let mut names = Vec::new();
        no_mistakes_ts_facts::ast::for_each_bound_identifier(pattern, &mut |ident| {
            names.push(ident.name.to_string());
        });
        if let Some(scope) = self.scopes.last_mut() {
            scope.extend(names);
        }
    }

    fn scoped(&mut self, inside: impl FnOnce(&mut Self)) {
        self.scopes.push(std::collections::HashSet::new());
        inside(self);
        self.scopes.pop();
    }
}

impl<'a> Visit<'a> for Scan<'_, '_> {
    fn visit_assignment_expression(&mut self, assignment: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.note_defaulted(&assignment.left);
        if may_be_fragment(self.visitor, &assignment.right) {
            let line =
                byte_offset_to_line(self.visitor.source, assignment.right.span().start as usize)
                    as u32;
            let mut entries = Vec::new();
            for_each_assigned_name(&assignment.left, &mut |name| {
                if !self.shadowed(name) {
                    entries.push((name.to_string(), line));
                }
            });
            self.entries.extend(entries);
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_variable_declarator(&mut self, declarator: &oxc_ast::ast::VariableDeclarator<'a>) {
        self.bind(&declarator.id);
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_formal_parameter(&mut self, parameter: &oxc_ast::ast::FormalParameter<'a>) {
        self.bind(&parameter.pattern);
        walk::walk_formal_parameter(self, parameter);
    }

    fn visit_function(
        &mut self,
        function: &oxc_ast::ast::Function<'a>,
        flags: oxc_syntax::scope::ScopeFlags,
    ) {
        self.scoped(|scan| walk::walk_function(scan, function, flags));
    }

    fn visit_arrow_function_expression(
        &mut self,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
    ) {
        self.scoped(|scan| walk::walk_arrow_function_expression(scan, arrow));
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        self.scoped(|scan| walk::walk_block_statement(scan, block));
    }
}

/// An exported mutable binding may receive its fragment after the
/// declaration — `export let filter; filter = sql`…`;` or the same write
/// through destructuring — and nowhere the declaration scan looks. What an
/// assignment anywhere in the module gives
/// an exported name is what an importer may read, so the fragment entry
/// stands exactly as the initialized one does; without it the missing entry
/// binds as a scalar and the lock leaves no trace.
pub(super) fn note_assignment_fragments(visitor: &mut ScopeVisitor<'_>, program: &Program<'_>) {
    let mut scan = Scan {
        visitor,
        entries: Vec::new(),
        scopes: vec![std::collections::HashSet::new()],
    };
    scan.visit_program(program);
    let entries = std::mem::take(&mut scan.entries);
    for (name, line) in entries {
        scan.visitor
            .exported_constants
            .entry(name)
            .or_insert_with(|| ExportedConstant {
                numeric: false,
                member_read: None,
                fragment: true,
                sql: RecoveredSql {
                    invocations: Default::default(),
                    origins: Vec::new(),
                    sql: String::new(),
                    line,
                    positions: Vec::new(),
                },
            });
    }
}
