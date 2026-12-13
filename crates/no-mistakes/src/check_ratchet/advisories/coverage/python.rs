use super::declarations::DeclarationSpan;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, PySourceType, Stmt, StmtFunctionDef};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;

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
    };
    collector.visit_body(parsed.suite());
    Ok(collector.spans)
}

struct PythonCollector {
    line_starts: Vec<usize>,
    scope: Vec<String>,
    spans: Vec<DeclarationSpan>,
}

impl<'a> Visitor<'a> for PythonCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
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
