use super::declarations::DeclarationSpan;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, PySourceType, Stmt, StmtFunctionDef};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::{Ranged, TextRange};
use std::collections::BTreeMap;

pub(super) fn collect(source: &str) -> Result<Vec<DeclarationSpan>, String> {
    let parsed = parse_unchecked_source(source, PySourceType::Python);
    if !parsed.errors().is_empty() {
        return Err("failed to parse Python source for declaration scopes".to_owned());
    }
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|idx| idx + 1))
        .collect();
    let mut collector = PythonCollector {
        line_starts,
        scope: Vec::new(),
        spans: Vec::new(),
        branches: Vec::new(),
        contexts: Vec::new(),
    };
    collector.visit_body(parsed.suite());
    // Keep existing names for unambiguous declarations. Only duplicates
    // need their conditional context to distinguish identical missed lines.
    let mut counts = BTreeMap::new();
    for span in &collector.spans {
        *counts.entry(span.name.clone()).or_insert(0usize) += 1;
    }
    for (span, path) in collector.spans.iter_mut().zip(collector.contexts) {
        if counts[&span.name] > 1 {
            for (arm, range) in path {
                let key = parsed
                    .tokens()
                    .in_range(range)
                    .iter()
                    .filter(|token| !token.kind().is_trivia())
                    .map(|token| &source[token.range()])
                    .collect::<Vec<_>>()
                    .join(" ");
                span.name.push_str(&format!("@{arm}({key})"));
            }
        }
    }
    Ok(collector.spans)
}

struct PythonCollector {
    line_starts: Vec<usize>,
    scope: Vec<String>,
    spans: Vec<DeclarationSpan>,
    branches: Vec<(&'static str, TextRange)>,
    contexts: Vec<Vec<(&'static str, TextRange)>>,
}

impl<'a> Visitor<'a> for PythonCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::If(stmt) => {
                self.branches.push(("if", stmt.test.range()));
                self.visit_body(&stmt.body);
                self.branches.pop();
                if !stmt.elif_else_clauses.is_empty() {
                    self.branches.push(("else", stmt.test.range()));
                    for clause in &stmt.elif_else_clauses {
                        let depth = self.branches.len();
                        if let Some(test) = &clause.test {
                            self.branches.push(("elif", test.range()));
                        }
                        self.visit_body(&clause.body);
                        self.branches.truncate(depth);
                    }
                    self.branches.pop();
                }
            }
            Stmt::Match(stmt) => {
                self.branches.push(("match", stmt.subject.range()));
                for case in &stmt.cases {
                    let depth = self.branches.len();
                    self.branches.push(("case", case.pattern.range()));
                    if let Some(guard) = &case.guard {
                        self.branches.push(("guard", guard.range()));
                    }
                    self.visit_body(&case.body);
                    self.branches.truncate(depth);
                }
                self.branches.pop();
            }
            Stmt::ClassDef(class_def) => {
                self.scope.push(class_def.name.to_string());
                self.visit_body(&class_def.body);
                self.scope.pop();
            }
            Stmt::FunctionDef(func_def) => {
                let local = function_name(func_def);
                let name = if self.scope.is_empty() {
                    local.clone()
                } else {
                    format!("{}::{local}", self.scope.join("::"))
                };
                let range = func_def.range();
                let start = range.start().to_usize();
                let end = range.end().to_usize().saturating_sub(1).max(start);
                self.contexts.push(self.branches.clone());
                self.spans.push(DeclarationSpan {
                    name,
                    start_line: self.line_starts.partition_point(|&offset| offset <= start),
                    end_line: self.line_starts.partition_point(|&offset| offset <= end),
                });
                self.scope.push(local);
                self.visit_body(&func_def.body);
                self.scope.pop();
            }
            _ => walk_stmt(self, stmt),
        }
    }
}

// The getter owns the property's ordinary name. Its decorator can be
// imported, aliased or shadowed without changing the declaration. Only the
// additional write and delete accessors need a distinct identity.
fn function_name(function: &StmtFunctionDef) -> String {
    let name = function.name.as_str();
    for decorator in &function.decorator_list {
        if let Expr::Attribute(attr) = &decorator.expression {
            let role = attr.attr.as_str();
            if matches!(role, "setter" | "deleter") {
                return format!("{name}::{role}");
            }
        }
    }
    name.to_owned()
}
