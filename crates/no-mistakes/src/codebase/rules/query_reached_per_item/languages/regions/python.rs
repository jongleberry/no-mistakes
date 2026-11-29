use super::{LoopCall, Scan};
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Comprehension, Expr, Parameters, PySourceType, Stmt};
use ruff_python_parser::parse_unchecked_source;

pub(super) fn scan(source: &str) -> Scan {
    let parsed = parse_unchecked_source(source, PySourceType::Python);
    if parsed.suite().is_empty() && !parsed.errors().is_empty() {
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
        shadow_stack: Vec::new(),
        loop_stack: Vec::new(),
    };
    visitor.visit_body(parsed.suite());
    visitor.scan
}

struct PythonVisitor {
    line_starts: Vec<usize>,
    scan: Scan,
    fn_stack: Vec<String>,
    shadow_stack: Vec<Vec<String>>,
    loop_stack: Vec<&'static str>,
}

impl PythonVisitor {
    fn line_of(&self, offset: usize) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }

    fn record_call(&mut self, callee: &str, line: u32) {
        if let Some(function) = self.fn_stack.last() {
            self.scan
                .body_calls
                .push((function.clone(), callee.to_string()));
        }
        if let Some(construct) = self.loop_stack.last() {
            self.scan.loops.push(LoopCall {
                line,
                callee: callee.to_string(),
                construct,
                function: self
                    .fn_stack
                    .last()
                    .cloned()
                    .unwrap_or_else(|| "<module>".to_string()),
            });
        }
    }

    fn visit_param_defaults(&mut self, params: &Parameters) {
        for param in params.iter_non_variadic_params() {
            if let Some(default) = &param.default {
                self.visit_expr(default);
            }
        }
    }

    fn visit_comp(
        &mut self,
        generators: &[Comprehension],
        deferred: bool,
        body: impl FnOnce(&mut Self),
    ) {
        let [first, rest @ ..] = generators else {
            return;
        };
        self.visit_expr(&first.iter);
        let saved_fns = deferred.then(|| std::mem::take(&mut self.fn_stack));
        let saved_loops = deferred.then(|| std::mem::take(&mut self.loop_stack));
        self.loop_stack.push("for");
        for cond in &first.ifs {
            self.visit_expr(cond);
        }
        for gen in rest {
            self.visit_expr(&gen.iter);
            for cond in &gen.ifs {
                self.visit_expr(cond);
            }
        }
        body(self);
        self.loop_stack.pop();
        if let Some(loops) = saved_loops {
            self.loop_stack = loops;
        }
        if let Some(fns) = saved_fns {
            self.fn_stack = fns;
        }
    }
}

impl<'a> Visitor<'a> for PythonVisitor {
    fn visit_annotation(&mut self, _expr: &'a Expr) {}

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(def) => {
                for decorator in &def.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.visit_param_defaults(&def.parameters);
                let name = def.name.to_string();
                let mut shadows: Vec<String> = def
                    .parameters
                    .iter()
                    .map(|param| param.name().to_string())
                    .collect();
                if let Some(outer) = self.shadow_stack.last() {
                    shadows.extend(outer.iter().cloned());
                }
                self.scan.functions.push(name.clone());
                self.scan.shadows.push((name.clone(), shadows.clone()));
                let saved = std::mem::take(&mut self.loop_stack);
                self.fn_stack.push(name);
                self.shadow_stack.push(shadows);
                self.visit_body(&def.body);
                self.shadow_stack.pop();
                self.fn_stack.pop();
                self.loop_stack = saved;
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
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(call) => {
                let line = self.line_of(call.range_start.to_usize());
                if let Some(chain) = name_chain(&call.func) {
                    self.record_call(&chain, line);
                } else if let Expr::Attribute(attr) = &*call.func {
                    self.visit_expr(&attr.value);
                    self.record_call(&format!("<expr>.{}", attr.attr), line);
                } else {
                    self.visit_expr(&call.func);
                    self.record_call("<expr>", line);
                }
                self.visit_arguments(&call.arguments);
            }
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

fn name_chain(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", name_chain(&attr.value)?, attr.attr)),
        _ => None,
    }
}
