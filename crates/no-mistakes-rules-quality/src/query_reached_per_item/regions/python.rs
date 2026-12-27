mod bindings;
mod builtins;
mod calls;
mod comprehensions;
mod known;

use super::Scan;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, Parameters, PySourceType, Stmt};
use ruff_python_parser::parse_unchecked_source;

pub(super) fn scan(source: &str) -> Scan {
    let parsed = parse_unchecked_source(source, PySourceType::Python);
    if !parsed.errors().is_empty() {
        return Scan {
            unparseable: true,
            ..Scan::default()
        };
    }
    let mut visitor = PythonVisitor {
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect(),
        scan: Scan::default(),
        fn_stack: Vec::new(),
        temporary_shadows: Vec::new(),
        module_bindings: bindings::shadows(parsed.suite(), true),
        direct_definition: true,
        module_functions: parsed
            .suite()
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::FunctionDef(def) => Some(def.name.to_string()),
                _ => None,
            })
            .collect(),
        known: Vec::new(),
        shadow_stack: Vec::new(),
        loop_stack: Vec::new(),
    };
    visitor
        .scan
        .shadows
        .push(("<module>".to_owned(), visitor.module_bindings.clone()));
    visitor.known.push(known::scope(
        parsed.suite(),
        &visitor.module_bindings,
        &visitor.module_functions,
    ));
    visitor.visit_body(parsed.suite());
    visitor.scan
}

struct PythonVisitor {
    line_starts: Vec<usize>,
    scan: Scan,
    fn_stack: Vec<String>,
    temporary_shadows: Vec<String>,
    module_bindings: Vec<String>,
    direct_definition: bool,
    module_functions: Vec<String>,
    known: Vec<known::Scope>,
    shadow_stack: Vec<Vec<String>>,
    loop_stack: Vec<&'static str>,
}

impl PythonVisitor {
    fn line_of(&self, offset: usize) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
}

impl<'a> Visitor<'a> for PythonVisitor {
    fn visit_annotation(&mut self, _expr: &'a Expr) {}

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let direct = std::mem::replace(&mut self.direct_definition, false);
        match stmt {
            Stmt::FunctionDef(def) => {
                for decorator in &def.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.visit_param_defaults(&def.parameters);
                let name = if direct {
                    def.name.to_string()
                } else {
                    format!("{}\0{}", def.name, def.range.start().to_usize())
                };
                let mut shadows: Vec<String> = def
                    .parameters
                    .iter()
                    .map(|param| param.name().to_string())
                    .collect();
                shadows.extend(bindings::shadows(&def.body, false));
                self.known.push(known::scope(&def.body, &shadows, &[]));
                shadows.extend(
                    self.shadow_stack
                        .last()
                        .unwrap_or(&self.module_bindings)
                        .iter()
                        .cloned(),
                );
                if def.is_async {
                    self.scan.async_functions.insert(name.clone());
                }
                self.scan.functions.push(name.clone());
                self.scan.shadows.push((name.clone(), shadows.clone()));
                let saved = std::mem::take(&mut self.loop_stack);
                // Methods do not close over the enclosing class namespace.
                let temporary = std::mem::take(&mut self.temporary_shadows);
                self.fn_stack.push(name);
                self.shadow_stack.push(shadows);
                self.visit_body(&def.body);
                self.shadow_stack.pop();
                self.known.pop();
                self.fn_stack.pop();
                self.temporary_shadows = temporary;
                self.loop_stack = saved;
            }
            Stmt::ClassDef(def) => {
                for decorator in &def.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(params) = &def.type_params {
                    self.visit_type_params(params);
                }
                if let Some(args) = &def.arguments {
                    self.visit_arguments(args);
                }
                let names = bindings::shadows(&def.body, false);
                let outer = std::mem::replace(&mut self.temporary_shadows, names);
                self.visit_body(&def.body);
                self.temporary_shadows = outer;
            }
            Stmt::AnnAssign(assign) => {
                if self.fn_stack.is_empty() {
                    self.visit_expr(&assign.annotation);
                }
                self.visit_expr(&assign.target);
                if let Some(value) = &assign.value {
                    self.visit_expr(value);
                }
            }
            Stmt::For(stmt_for) => {
                self.visit_expr(&stmt_for.iter);
                self.loop_stack.push("for");
                self.visit_expr(&stmt_for.target);
                self.visit_body(&stmt_for.body);
                self.loop_stack.pop();
                self.visit_body(&stmt_for.orelse);
            }
            Stmt::While(stmt_while) => {
                self.loop_stack.push("while");
                self.visit_expr(&stmt_while.test);
                self.visit_body(&stmt_while.body);
                self.loop_stack.pop();
                self.visit_body(&stmt_while.orelse);
            }
            _ => walk_stmt(self, stmt),
        }
        self.direct_definition = direct;
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Yield(_) | Expr::YieldFrom(_) => {
                if let Some(name) = self.fn_stack.last() {
                    self.scan.generators.insert(name.clone());
                }
                walk_expr(self, expr);
            }
            Expr::Call(call) => self.visit_call(call, false),
            Expr::Await(expr) => match &*expr.value {
                Expr::Call(call) => self.visit_call(call, true),
                value => self.visit_expr(value),
            },
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_param_defaults(params);
                }
                let saved_loops = std::mem::take(&mut self.loop_stack);
                let saved_fns = std::mem::take(&mut self.fn_stack);
                self.visit_expr(&lambda.body);
                self.fn_stack = saved_fns;
                self.loop_stack = saved_loops;
            }
            Expr::ListComp(c) => self.visit_comp(&c.generators, false, |v| v.visit_expr(&c.elt)),
            Expr::SetComp(c) => self.visit_comp(&c.generators, false, |v| v.visit_expr(&c.elt)),
            Expr::Generator(c) => self.visit_comp(&c.generators, true, |v| v.visit_expr(&c.elt)),
            Expr::DictComp(c) => self.visit_comp(&c.generators, false, |v| {
                if let Some(key) = &c.key {
                    v.visit_expr(key);
                }
                v.visit_expr(&c.value);
            }),
            _ => walk_expr(self, expr),
        }
    }
}
