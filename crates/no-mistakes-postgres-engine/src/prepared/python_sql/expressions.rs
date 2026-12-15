use super::{calls, names, Collector, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Comprehension, Expr, ExprCall, ExprIf, Parameters};

impl Collector<'_> {
    pub(super) fn expression(&mut self, node: &Expr, names: &mut Scope) {
        Expressions {
            collector: self,
            names,
            assigned: false,
        }
        .visit_expr(node);
    }
}

struct Expressions<'walk, 'source> {
    collector: &'walk mut Collector<'source>,
    names: &'walk mut Scope,
    assigned: bool,
}

impl<'ast> Visitor<'ast> for Expressions<'_, '_> {
    fn visit_expr(&mut self, node: &'ast Expr) {
        match node {
            Expr::StringLiteral(node) => {
                if let Some(literals) = &mut self.collector.literals {
                    let span = (node.range.start().to_u32(), node.range.end().to_u32());
                    literals.insert(span, format!("string:{}", node.value.to_str()));
                }
            }
            Expr::BytesLiteral(node) => {
                if let Some(literals) = &mut self.collector.literals {
                    let span = (node.range.start().to_u32(), node.range.end().to_u32());
                    let bytes: Vec<u8> = node.value.bytes().collect();
                    literals.insert(span, format!("bytes:{bytes:?}"));
                }
            }
            Expr::Named(node) => {
                self.visit_expr(&node.value);
                names::hide_target(self.names, &node.target);
                self.assigned = true;
            }
            Expr::Lambda(node) => self.lambda(node.parameters.as_deref(), &node.body),
            Expr::If(node) => self.conditional(node),
            Expr::ListComp(node) => self.comprehension(&node.generators, [&*node.elt]),
            Expr::SetComp(node) => self.comprehension(&node.generators, [&*node.elt]),
            Expr::DictComp(node) => self.comprehension(
                &node.generators,
                node.key.as_deref().into_iter().chain([&*node.value]),
            ),
            Expr::Generator(node) => self.comprehension(&node.generators, [&*node.elt]),
            Expr::Call(call) => self.call(call),
            _ => visitor::walk_expr(self, node),
        }
    }
}

impl Expressions<'_, '_> {
    fn conditional(&mut self, node: &ExprIf) {
        self.visit_expr(&node.test);
        let mut alternative = self.names.clone();
        self.visit_expr(&node.body);
        let mut branch = Expressions {
            collector: self.collector,
            names: &mut alternative,
            assigned: false,
        };
        branch.visit_expr(&node.orelse);
        self.assigned |= branch.assigned;
        self.names
            .retain(|name, proof| alternative.get(name) == Some(proof));
    }

    fn call(&mut self, call: &ExprCall) {
        let executed = calls::executed_call(self.collector.source, call, self.names);
        self.visit_expr(&call.func);
        for argument in call.arguments.iter_source_order() {
            self.visit_expr(argument.value());
        }
        self.collector.calls.extend(executed);
    }

    fn lambda(&mut self, parameters: Option<&Parameters>, body: &Expr) {
        let mut scoped = if let Some(parameters) = parameters {
            for default in parameters
                .iter_non_variadic_params()
                .filter_map(|param| param.default())
            {
                self.visit_expr(default);
            }
            let mut scoped = self.names.clone();
            for parameter in parameters.iter() {
                scoped.remove(parameter.name().as_str());
            }
            scoped
        } else {
            self.names.clone()
        };
        self.collector.expression(body, &mut scoped);
    }

    fn comprehension<'expr>(
        &mut self,
        generators: &[Comprehension],
        result: impl IntoIterator<Item = &'expr Expr>,
    ) {
        let mut names = self.names.clone();
        let mut scoped = Expressions {
            collector: self.collector,
            names: &mut names,
            assigned: false,
        };
        for generator in generators {
            scoped.visit_expr(&generator.iter);
            names::hide_target(scoped.names, &generator.target);
            for predicate in &generator.ifs {
                scoped.visit_expr(predicate);
            }
        }
        for expression in result {
            scoped.visit_expr(expression);
        }
        if scoped.assigned {
            self.names.clear();
            self.assigned = true;
        }
    }
}
