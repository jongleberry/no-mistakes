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
        property_aliases: Vec::new(),
        spans: Vec::new(),
    };
    collector.visit_body(parsed.suite());
    Ok(collector.spans)
}

struct PythonCollector {
    line_starts: Vec<usize>,
    scope: Vec<String>,
    property_aliases: Vec<String>,
    spans: Vec<DeclarationSpan>,
}

impl<'a> Visitor<'a> for PythonCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ImportFrom(import)
                if import.level == 0
                    && import
                        .module
                        .as_ref()
                        .is_some_and(|m| m.as_str() == "builtins") =>
            {
                for alias in &import.names {
                    if alias.name.as_str() == "property" {
                        if let Some(local) = &alias.asname {
                            self.property_aliases.push(local.to_string());
                        }
                    }
                }
            }
            Stmt::ClassDef(class_def) => {
                self.scope.push(class_def.name.to_string());
                let saved = self.property_aliases.len();
                self.visit_body(&class_def.body);
                self.property_aliases.truncate(saved);
                self.scope.pop();
            }
            Stmt::FunctionDef(func_def) => {
                let local = function_name(func_def, &self.property_aliases);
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
                let saved = self.property_aliases.len();
                self.visit_body(&func_def.body);
                self.property_aliases.truncate(saved);
                self.scope.pop();
            }
            _ => walk_stmt(self, stmt),
        }
    }
}

fn function_name(function: &StmtFunctionDef, aliases: &[String]) -> String {
    let name = function.name.as_str();
    for decorator in &function.decorator_list {
        let role = match &decorator.expression {
            Expr::Name(id)
                if id.id.as_str() == "property"
                    || aliases.iter().any(|alias| alias == id.id.as_str()) =>
            {
                "getter"
            }
            Expr::Attribute(attr) => match attr.attr.as_str() {
                "property" => "getter",
                role @ ("getter" | "setter" | "deleter") => role,
                _ => continue,
            },
            _ => continue,
        };
        return format!("{name}::{role}");
    }
    name.to_owned()
}
