use super::{calls, names, Collector, Scope};
use rustpython_parser::ast::{Arguments, Comprehension, Expr, ExprCall};

impl Collector<'_> {
    pub(super) fn expression(&mut self, node: &Expr, names: &mut Scope) {
        Expressions {
            collector: self,
            names,
            assigned: false,
        }
        .visit(node);
    }
}

struct Expressions<'walk, 'source> {
    collector: &'walk mut Collector<'source>,
    names: &'walk mut Scope,
    assigned: bool,
}

impl Expressions<'_, '_> {
    fn visit(&mut self, node: &Expr) {
        match node {
            Expr::BoolOp(node) => self.each(&node.values),
            Expr::NamedExpr(node) => {
                self.visit(&node.value);
                names::hide_target(self.names, &node.target);
                self.assigned = true;
            }
            Expr::BinOp(node) => self.each([node.left.as_ref(), node.right.as_ref()]),
            Expr::UnaryOp(node) => self.visit(&node.operand),
            Expr::Lambda(node) => self.lambda(&node.args, &node.body),
            Expr::IfExp(node) => {
                self.visit(&node.test);
                let mut alternative = self.names.clone();
                self.visit(&node.body);
                let mut branch = Expressions {
                    collector: self.collector,
                    names: &mut alternative,
                    assigned: false,
                };
                branch.visit(&node.orelse);
                self.assigned |= branch.assigned;
                self.names
                    .retain(|name, proof| alternative.get(name) == Some(proof));
            }
            Expr::Dict(node) => {
                for (key, value) in node.keys.iter().zip(&node.values) {
                    self.each(key);
                    self.visit(value);
                }
            }
            Expr::Set(node) => self.each(&node.elts),
            Expr::ListComp(node) => self.comprehension(&node.generators, [node.elt.as_ref()]),
            Expr::SetComp(node) => self.comprehension(&node.generators, [node.elt.as_ref()]),
            Expr::DictComp(node) => {
                self.comprehension(&node.generators, [node.key.as_ref(), node.value.as_ref()])
            }
            Expr::GeneratorExp(node) => self.comprehension(&node.generators, [node.elt.as_ref()]),
            Expr::Await(node) => self.visit(&node.value),
            Expr::Yield(node) => self.each(node.value.as_deref()),
            Expr::YieldFrom(node) => self.visit(&node.value),
            Expr::Compare(node) => {
                self.visit(&node.left);
                self.each(&node.comparators);
            }
            Expr::Call(call) => self.call(call),
            Expr::FormattedValue(node) => {
                self.visit(&node.value);
                self.each(node.format_spec.as_deref());
            }
            Expr::JoinedStr(node) => self.each(&node.values),
            Expr::Attribute(node) => self.visit(&node.value),
            Expr::Subscript(node) => self.each([node.value.as_ref(), node.slice.as_ref()]),
            Expr::Starred(node) => self.visit(&node.value),
            Expr::List(node) => self.each(&node.elts),
            Expr::Tuple(node) => self.each(&node.elts),
            Expr::Slice(node) => self.each(
                [
                    node.lower.as_deref(),
                    node.upper.as_deref(),
                    node.step.as_deref(),
                ]
                .into_iter()
                .flatten(),
            ),
            Expr::Constant(_) | Expr::Name(_) => {}
        }
    }

    fn each<'expr>(&mut self, nodes: impl IntoIterator<Item = &'expr Expr>) {
        for node in nodes {
            self.visit(node);
        }
    }

    fn call(&mut self, call: &ExprCall) {
        let executed = calls::executed_call(self.collector.source, call, self.names);
        self.visit(&call.func);
        self.each(&call.args);
        self.each(call.keywords.iter().map(|keyword| &keyword.value));
        self.collector.calls.extend(executed);
    }

    fn lambda(&mut self, arguments: &Arguments, body: &Expr) {
        let positional = arguments
            .posonlyargs
            .iter()
            .chain(&arguments.args)
            .chain(&arguments.kwonlyargs);
        for argument in positional.clone() {
            self.each(argument.default.as_deref());
        }
        let mut scoped = self.names.clone();
        for argument in positional
            .map(|argument| &argument.def)
            .chain(arguments.vararg.as_deref())
            .chain(arguments.kwarg.as_deref())
        {
            scoped.remove(argument.arg.as_str());
        }
        self.collector.expression(body, &mut scoped);
    }

    fn comprehension<const N: usize>(&mut self, generators: &[Comprehension], result: [&Expr; N]) {
        let mut names = self.names.clone();
        let mut scoped = Expressions {
            collector: self.collector,
            names: &mut names,
            assigned: false,
        };
        for generator in generators {
            scoped.visit(&generator.iter);
            names::hide_target(scoped.names, &generator.target);
            scoped.each(&generator.ifs);
        }
        scoped.each(result);
        if scoped.assigned {
            self.names.clear();
            self.assigned = true;
        }
    }
}
