use super::{normalize_path, Loader};
use ruff_python_ast::visitor::{walk_expr, Visitor};
use ruff_python_ast::{Expr, ExprGenerator};

impl<'a> Loader<'a> {
    pub(super) fn expression(&mut self, expr: &'a Expr) {
        if let Expr::Named(named) = expr {
            self.visit_expr(&named.value);
            self.bind(&named.target, self.paths_for(&named.value));
            return;
        }
        if let Expr::Generator(generator) = expr {
            // Python captures the outer iterable when the generator is created.
            let saved = self.scope.clone();
            if let Some(first) = generator.generators.first() {
                self.visit_expr(&first.iter);
                self.bind_iteration(&first.target, &first.iter);
                self.generators.push((generator, self.scope.clone()));
                self.generator_body(generator);
            }
            self.scope = saved;
            return;
        }
        if matches!(
            expr,
            Expr::ListComp(_) | Expr::SetComp(_) | Expr::DictComp(_)
        ) {
            let saved = self.scope.clone();
            walk_expr(self, expr);
            self.scope = saved;
            return;
        }
        walk_expr(self, expr);
        if let Expr::Yield(item) = expr {
            if let Some(value) = &item.value {
                self.results.extend(self.paths_for(value));
            }
        }
        if let Expr::YieldFrom(item) = expr {
            self.results.extend(self.paths_for(&item.value));
        }
        if matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_)) {
            self.returns.merge(self.scope.clone());
        }
        if let Expr::Call(call) = expr {
            if let Expr::Name(name) = call.func.as_ref() {
                self.call_helper(name.id.as_str(), call);
            } else if let Expr::Attribute(attr) = call.func.as_ref() {
                if let [value] = call.arguments.args.as_ref() {
                    if matches!(attr.attr.as_str(), "append" | "extend") {
                        self.extend_paths(&attr.value, value);
                    }
                }
                if matches!(attr.value.as_ref(), Expr::Name(name) if name.id.as_str() == "self") {
                    self.call_helper(&format!("self.{}", attr.attr), call);
                }
            }
            if self.named(&call.func, "jinja2.FileSystemLoader")
                || self.named(&call.func, "jinja2.loaders.FileSystemLoader")
            {
                if let Some(arg) = call.arguments.find_argument("searchpath", 0) {
                    for root in self.paths_for(arg.value()) {
                        self.roots.insert(normalize_path(&root));
                    }
                }
            }
        }
    }

    fn generator_body(&mut self, generator: &'a ExprGenerator) {
        for condition in &generator.generators[0].ifs {
            self.visit_expr(condition);
        }
        for part in generator.generators.iter().skip(1) {
            self.visit_comprehension(part);
        }
        self.visit_expr(&generator.elt);
    }

    pub(super) fn consume_generators(&mut self) {
        for (generator, captured) in std::mem::take(&mut self.generators) {
            let saved = self.scope.clone();
            self.scope.merge(captured);
            self.generator_body(generator);
            self.scope = saved;
        }
    }
}
