use super::{native, FunctionComplexity, Path, SourceStore};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Comprehension, ExceptHandler, Expr, MatchCase, Stmt};
use ruff_text_size::{Ranged, TextRange};

pub(super) fn collect(
    sources: &SourceStore,
    path: &Path,
    source: &str,
    file: &str,
) -> Result<native::Projections, String> {
    if crate::codebase::ts_source::django_generated(source)
        || source
            .split(['\r', '\n'])
            .take_while(|line| line.trim().is_empty() || line.starts_with('#'))
            .any(|line| line.starts_with("# Code generated ") && line.ends_with(" DO NOT EDIT."))
    {
        return Ok(native::Projections::default());
    }
    let module = sources.python_module(path, source)?;
    let mut walk = Walk {
        file,
        source,
        starts: std::iter::once(0)
            .chain(source.match_indices(['\n', '\r']).filter_map(|(i, ch)| {
                (ch == "\n" || source.as_bytes().get(i + 1) != Some(&b'\n')).then_some(i + 1)
            }))
            .collect(),
        scope: vec![],
        functions: vec![],
        bodies: vec![],
        current: None,
        in_class: false,
        postponed: module.body.iter().any(|s| {
            matches!(s, Stmt::ImportFrom(i) if i.level == 0
            && i.module.as_ref().is_some_and(|m| m.as_str() == "__future__")
            && i.names.iter().any(|n| n.name.as_str() == "annotations"))
        }),
    };
    walk.visit_body(&module.body);
    let mut projection = native::standard(walk.functions);
    for (index, line) in walk.bodies {
        projection
            .body_starts
            .insert(projection.standard[index].body_key().into_owned(), line);
    }
    Ok(projection)
}

struct Walk<'a> {
    file: &'a str,
    source: &'a str,
    starts: Vec<usize>,
    scope: Vec<String>,
    bodies: Vec<(usize, u32)>,
    functions: Vec<(FunctionComplexity, &'a str)>,
    current: Option<usize>,
    in_class: bool,
    postponed: bool,
}

impl Walk<'_> {
    fn add(&mut self, amount: usize) {
        if let Some(i) = self.current {
            self.functions[i].0.complexity += amount as u32;
        }
    }

    fn enter(&mut self, name: &str, range: TextRange, body: impl FnOnce(&mut Self)) {
        let parent = self.current.replace(self.functions.len());
        self.scope.push(name.into());
        let line = |pos| self.starts.partition_point(|start| *start <= pos) as u32;
        self.functions.push((
            FunctionComplexity {
                file: self.file.into(),
                name: self.scope.join("::"),
                start_line: line(range.start().to_usize()),
                end_line: line(range.end().to_usize().saturating_sub(1)),
                complexity: 1,
            },
            &self.source[range],
        ));
        let class = std::mem::take(&mut self.in_class);
        body(self);
        self.in_class = class;
        self.scope.pop();
        self.current = parent;
    }
}

impl<'a> Visitor<'a> for Walk<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(f) => {
                for decorator in &f.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.visit_parameters(&f.parameters);
                if let Some(annotation) = &f.returns {
                    self.visit_annotation(annotation);
                }
                if let Some(first) = f.body.first() {
                    let pos = first.start().to_usize();
                    let line = self.starts.partition_point(|start| *start <= pos) as u32;
                    self.bodies.push((self.functions.len(), line));
                }
                return self.enter(
                    f.name.as_str(),
                    TextRange::new(f.name.start(), f.end()),
                    |w| w.visit_body(&f.body),
                );
            }
            Stmt::AnnAssign(a) if self.current.is_some() && !self.in_class => {
                self.visit_expr(&a.target);
                if let Some(value) = &a.value {
                    self.visit_expr(value);
                }
                return;
            }
            Stmt::ClassDef(c) => {
                for decorator in &c.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(arguments) = &c.arguments {
                    self.visit_arguments(arguments);
                }
                self.scope.push(c.name.to_string());
                let class = std::mem::replace(&mut self.in_class, true);
                self.visit_body(&c.body);
                self.in_class = class;
                self.scope.pop();
                return;
            }
            Stmt::If(i) => self.add(
                1 + i
                    .elif_else_clauses
                    .iter()
                    .filter(|c| c.test.is_some())
                    .count(),
            ),
            Stmt::For(_) | Stmt::While(_) => self.add(1),
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }
    fn visit_annotation(&mut self, expr: &'a Expr) {
        if !self.postponed {
            self.visit_expr(expr);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    self.visit_parameters(parameters);
                }
                return self.enter("<lambda>", lambda.range(), |w| w.visit_expr(&lambda.body));
            }
            Expr::If(_) => self.add(1),
            Expr::BoolOp(b) => self.add(b.values.len().saturating_sub(1)),
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
    fn visit_comprehension(&mut self, c: &'a Comprehension) {
        self.add(1 + c.ifs.len());
        visitor::walk_comprehension(self, c);
    }
    fn visit_except_handler(&mut self, e: &'a ExceptHandler) {
        self.add(1);
        visitor::walk_except_handler(self, e);
    }
    fn visit_match_case(&mut self, c: &'a MatchCase) {
        self.add(usize::from(!c.pattern.is_irrefutable()) + usize::from(c.guard.is_some()));
        visitor::walk_match_case(self, c);
    }
}
