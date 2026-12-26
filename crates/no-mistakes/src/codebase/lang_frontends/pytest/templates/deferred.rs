use super::{Loader, Paths};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Stmt, StmtFunctionDef};

#[derive(Clone)]
pub(super) enum Body<'a> {
    Function(&'a StmtFunctionDef, Paths),
    Class {
        marks: Vec<String>,
        attributes: Paths,
        methods: Vec<Body<'a>>,
    },
}

pub(super) type Helper<'a> = (&'a StmtFunctionDef, Paths, usize);

impl<'a> Loader<'a> {
    pub(super) fn defer_function(&mut self, function: &'a StmtFunctionDef) {
        let mut defaults: Paths = function
            .parameters
            .iter_non_variadic_params()
            .filter_map(|param| {
                let paths = self.paths_for(param.default()?);
                Some((param.name().to_string(), paths))
            })
            .collect();
        self.parametrize(&function.decorator_list, &mut defaults);
        for decorator in &function.decorator_list {
            let ruff_python_ast::Expr::Call(call) = &decorator.expression else {
                continue;
            };
            if self.names.is_fixture(&call.func) {
                if let Some(values) = call.arguments.find_keyword("params") {
                    defaults.insert("request.param".to_owned(), self.paths_for(&values.value));
                }
            }
        }
        if !self.in_class {
            let alternatives = self.functions.entry(function.name.to_string()).or_default();
            if !alternatives
                .iter()
                .any(|(f, _, _)| std::ptr::eq(*f, function))
            {
                alternatives.push((function, defaults.clone(), self.frames.len()));
            }
        }
        self.deferred.push(Body::Function(function, defaults));
    }

    pub(super) fn call_helper(&mut self, name: &str, call: &ruff_python_ast::ExprCall) {
        // Temporarily remove the callee to cut recursion. Bound repeated calls
        // across nested helpers just as we bound repeated loop analysis.
        if self.calls >= 256 {
            return;
        }
        let Some(helpers) = self.functions.remove(name) else {
            return;
        };
        for (function, defaults, depth) in &helpers {
            let paths = self.invoke(
                function,
                defaults,
                *depth,
                &call.arguments,
                name.starts_with("self."),
            );
            if !paths.is_empty() {
                self.call_paths
                    .entry(call.arguments.range.start())
                    .or_default()
                    .extend(paths);
            }
        }
        self.functions.insert(name.to_owned(), helpers);
    }

    fn invoke(
        &mut self,
        function: &'a StmtFunctionDef,
        defaults: &Paths,
        depth: usize,
        args: &ruff_python_ast::Arguments,
        method: bool,
    ) -> std::collections::BTreeSet<std::path::PathBuf> {
        self.calls += 1;
        let mut parameters = defaults.clone();
        let bound = method && !function.decorator_list.iter().any(|d| matches!(&d.expression, ruff_python_ast::Expr::Name(n) if n.id.as_str() == "staticmethod"));
        let mut positional = args.args.iter();
        for (param, value) in function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .skip(usize::from(bound))
            .zip(positional.by_ref())
        {
            parameters.insert(param.name().to_string(), self.paths_for(value));
        }
        if let Some(rest) = &function.parameters.vararg {
            let paths = positional.flat_map(|value| self.paths_for(value)).collect();
            parameters.insert(rest.name().to_string(), paths);
        }
        for keyword in &args.keywords {
            if let Some(key) = &keyword.arg {
                parameters.insert(key.to_string(), self.paths_for(&keyword.value));
            }
        }
        let saved = self.scope.clone();
        // Resolve arguments in the caller, then enter the defining namespace.
        if let Some(enclosing) = self.frames.get(depth) {
            self.scope = enclosing.clone();
            if method {
                self.scope.attributes = saved.attributes.clone();
            }
        }
        let deferred = std::mem::take(&mut self.deferred);
        let class = std::mem::take(&mut self.in_class);
        let paths = self.run_body(Body::Function(function, parameters));
        self.in_class = class;
        self.deferred = deferred;
        let instance = std::mem::take(&mut self.scope.attributes);
        self.scope = saved;
        if method {
            self.scope.attributes = instance;
        }
        paths
    }

    pub(super) fn execute(&mut self, body: &'a [Stmt]) {
        let generators = std::mem::take(&mut self.generators);
        self.visit_body(body);
        self.consume_generators();
        self.generators = generators;
        let items = std::mem::take(&mut self.deferred);
        if self.frames.is_empty() {
            self.seed_fixtures(&items);
        }
        for item in items {
            let saved = self.scope.clone();
            self.run_body(item);
            self.scope = saved;
        }
    }

    pub(super) fn run_body(
        &mut self,
        item: Body<'a>,
    ) -> std::collections::BTreeSet<std::path::PathBuf> {
        match item {
            Body::Function(function, mut defaults) => {
                if let Some(name) = self
                    .names
                    .declared(function)
                    .and_then(|fixture| fixture.name)
                {
                    if let Some(values) = self.indirect.get(&name) {
                        defaults
                            .entry("request.param".into())
                            .or_default()
                            .extend(values.iter().cloned());
                    }
                }
                let outer = std::mem::take(&mut self.returns);
                let results = std::mem::take(&mut self.results);
                for param in function.parameters.iter_non_variadic_params() {
                    let name = param.name().as_str();
                    if let Some(paths) = self.providers.get(name) {
                        self.scope.paths.insert(name.to_owned(), paths.clone());
                    }
                }
                let functions = self.functions.clone();
                self.frames.push(self.scope.clone());
                self.scope.paths.extend(defaults);
                self.execute(&function.body);
                self.scope
                    .merge(std::mem::replace(&mut self.returns, outer));
                self.frames.pop();
                self.functions = functions;
                if let Some(name) = self.names.declared(function).and_then(|f| f.name) {
                    self.providers
                        .entry(name)
                        .or_default()
                        .extend(std::mem::take(&mut self.results));
                }
                return std::mem::replace(&mut self.results, results);
            }
            Body::Class {
                marks,
                attributes,
                methods,
            } => self.run_class(attributes, methods, marks),
        }
        Default::default()
    }
}
