use super::declarations::DeclarationSpan;
use ruff_python_ast::comparable::{ComparableExpr, ComparablePattern};
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, PySourceType, Stmt, StmtFunctionDef};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;
use std::hash::{DefaultHasher, Hash, Hasher};

// Ruff compares decoded values and ignores positions and quote style.
// Key each arm independently so adding a sibling cannot rename it.
fn arm(kind: &str, value: impl Hash) -> String {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    format!("@{kind}({:016x})", hash.finish())
}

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
    };
    collector.visit_body(parsed.suite());
    Ok(collector.spans)
}

struct PythonCollector {
    line_starts: Vec<usize>,
    scope: Vec<String>,
    spans: Vec<DeclarationSpan>,
    branches: Vec<String>,
}

impl<'a> Visitor<'a> for PythonCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::If(stmt) => {
                self.branches
                    .push(arm("if", ComparableExpr::from(&stmt.test)));
                self.visit_body(&stmt.body);
                self.branches.pop();
                if !stmt.elif_else_clauses.is_empty() {
                    self.branches
                        .push(arm("else", ComparableExpr::from(&stmt.test)));
                    for clause in &stmt.elif_else_clauses {
                        let depth = self.branches.len();
                        if let Some(test) = &clause.test {
                            self.branches.push(arm("elif", ComparableExpr::from(test)));
                        }
                        self.visit_body(&clause.body);
                        self.branches.truncate(depth);
                    }
                    self.branches.pop();
                }
            }
            Stmt::Match(stmt) => {
                self.branches
                    .push(arm("match", ComparableExpr::from(&stmt.subject)));
                for case in &stmt.cases {
                    let depth = self.branches.len();
                    self.branches
                        .push(arm("case", ComparablePattern::from(&case.pattern)));
                    if let Some(guard) = &case.guard {
                        self.branches
                            .push(arm("guard", ComparableExpr::from(guard)));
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
                let name = name + &self.branches.concat();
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
