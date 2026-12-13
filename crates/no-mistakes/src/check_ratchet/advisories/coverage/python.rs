use super::declarations::DeclarationSpan;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ExprContext, PySourceType, Stmt, StmtFunctionDef};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;
use std::collections::BTreeSet;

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
        property_aliases: BTreeSet::from(["property".to_owned()]),
        class_outer: None,
        spans: Vec::new(),
    };
    collector.visit_body(parsed.suite());
    Ok(collector.spans)
}

struct PythonCollector {
    line_starts: Vec<usize>,
    scope: Vec<String>,
    property_aliases: BTreeSet<String>,
    class_outer: Option<BTreeSet<String>>,
    spans: Vec<DeclarationSpan>,
}

impl<'a> Visitor<'a> for PythonCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ImportFrom(import) => {
                let builtins = import.level == 0
                    && import
                        .module
                        .as_ref()
                        .is_some_and(|m| m.as_str() == "builtins");
                for alias in &import.names {
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                    if builtins && alias.name.as_str() == "property" {
                        self.property_aliases.insert(local.to_owned());
                    } else {
                        self.property_aliases.remove(local);
                    }
                }
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                    self.property_aliases
                        .remove(local.split('.').next().unwrap_or(local));
                }
            }
            Stmt::ClassDef(class_def) => {
                self.scope.push(class_def.name.to_string());
                self.nested_body(&class_def.body, None);
                self.scope.pop();
                self.property_aliases.remove(class_def.name.as_str());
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
                self.property_aliases.remove(func_def.name.as_str());
                self.nested_body(&func_def.body, Some(&func_def.parameters));
                self.scope.pop();
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if name.ctx != ExprContext::Load => {
                self.property_aliases.remove(name.id.as_str());
            }
            Expr::Tuple(_) | Expr::List(_) | Expr::Starred(_) => walk_expr(self, expr),
            _ => {}
        }
    }
}

impl PythonCollector {
    fn nested_body(&mut self, body: &[Stmt], parameters: Option<&ruff_python_ast::Parameters>) {
        // Decorators see the current class namespace, but a nested body
        // inherits the surrounding function or module bindings.
        let outer = self.class_outer.take();
        let inherited = outer.as_ref().unwrap_or(&self.property_aliases).clone();
        let saved = std::mem::replace(&mut self.property_aliases, inherited);
        if let Some(parameters) = parameters {
            for parameter in parameters.iter() {
                self.property_aliases.remove(parameter.name().as_str());
            }
        } else {
            self.class_outer = Some(self.property_aliases.clone());
        }
        self.visit_body(body);
        self.property_aliases = saved;
        self.class_outer = outer;
    }
}

fn function_name(function: &StmtFunctionDef, aliases: &BTreeSet<String>) -> String {
    let name = function.name.as_str();
    for decorator in &function.decorator_list {
        let role = match &decorator.expression {
            Expr::Name(id) if aliases.contains(id.id.as_str()) => "getter",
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
