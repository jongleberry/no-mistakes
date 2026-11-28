//! Per-function McCabe cyclomatic complexity walk over an already-parsed `oxc` AST.

mod naming;
mod visit;

use crate::model::{ComplexityOptions, FunctionComplexity, LineIndex};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;

pub(super) struct Frame {
    pub(super) name: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
    pub(super) complexity: u32,
}

pub(super) struct TsComplexityCollector<'s> {
    pub(super) file: &'s str,
    pub(super) source: &'s str,
    pub(super) lines: LineIndex,
    pub(super) options: ComplexityOptions,
    pub(super) class_stack: Vec<Option<String>>,
    pub(super) pending_name: Option<String>,
    pub(super) stack: Vec<Frame>,
    pub(super) finished: Vec<FunctionComplexity>,
}

impl TsComplexityCollector<'_> {
    pub(super) fn bump(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            top.complexity = top.complexity.saturating_add(1);
        }
    }

    pub(super) fn qualify_with_class(&self, member: String) -> String {
        match self.class_stack.last().and_then(|c| c.as_deref()) {
            Some(class_name) => format!("{class_name}::{member}"),
            None => member,
        }
    }

    pub(super) fn enter(&mut self, name: String, start: u32, end: u32) {
        let start_line = self.lines.line_of(start);
        let end_line = self.lines.end_line_of(start, end);
        self.stack.push(Frame {
            name,
            start_line,
            end_line,
            complexity: 1,
        });
    }

    pub(super) fn exit(&mut self) {
        if let Some(frame) = self.stack.pop() {
            self.finished.push(FunctionComplexity {
                file: self.file.to_string(),
                name: frame.name,
                start_line: frame.start_line,
                end_line: frame.end_line,
                complexity: frame.complexity,
            });
        }
    }
}

/// Collects per-function McCabe cyclomatic complexity from a prepared `oxc` AST.
pub fn collect_ts_complexity(
    program: &Program<'_>,
    source: &str,
    file: &str,
    options: ComplexityOptions,
) -> Vec<FunctionComplexity> {
    let mut collector = TsComplexityCollector {
        file,
        source,
        lines: LineIndex::new(source),
        options,
        class_stack: Vec::new(),
        pending_name: None,
        stack: Vec::new(),
        finished: Vec::new(),
    };
    collector.visit_program(program);
    collector.finished.sort_by(|a, b| {
        (a.start_line, a.end_line, &a.name).cmp(&(b.start_line, b.end_line, &b.name))
    });
    collector.finished
}
