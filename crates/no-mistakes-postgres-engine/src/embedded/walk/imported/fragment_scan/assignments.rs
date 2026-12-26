//! Fragment assignments to exported mutable bindings, collected program-wide.

use super::{may_be_fragment, ExportedConstant, RecoveredSql};
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::Program;
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

struct Scan<'v, 's> {
    visitor: &'v mut ScopeVisitor<'s>,
    entries: Vec<(String, u32)>,
}

impl<'a> Visit<'a> for Scan<'_, '_> {
    fn visit_assignment_expression(&mut self, assignment: &oxc_ast::ast::AssignmentExpression<'a>) {
        if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(target) = &assignment.left
        {
            if may_be_fragment(self.visitor, &assignment.right) {
                let line = byte_offset_to_line(
                    self.visitor.source,
                    assignment.right.span().start as usize,
                );
                self.entries.push((target.name.to_string(), line as u32));
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }
}

/// An exported mutable binding may receive its fragment after the
/// declaration — `export let filter; filter = sql`…`;` — and nowhere the
/// declaration scan looks. What an assignment anywhere in the module gives
/// an exported name is what an importer may read, so the fragment entry
/// stands exactly as the initialized one does; without it the missing entry
/// binds as a scalar and the lock leaves no trace.
pub(super) fn note_assignment_fragments(visitor: &mut ScopeVisitor<'_>, program: &Program<'_>) {
    let mut scan = Scan {
        visitor,
        entries: Vec::new(),
    };
    scan.visit_program(program);
    let entries = std::mem::take(&mut scan.entries);
    for (name, line) in entries {
        scan.visitor
            .exported_constants
            .entry(name)
            .or_insert_with(|| ExportedConstant {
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
