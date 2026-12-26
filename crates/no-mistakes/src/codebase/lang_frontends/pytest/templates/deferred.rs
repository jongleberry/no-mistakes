use super::{Loader, Paths};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Stmt, StmtFunctionDef};

#[derive(Clone)]
pub(super) enum Body<'a> {
    Function(&'a StmtFunctionDef, Paths),
    Class {
        attributes: Paths,
        methods: Vec<Body<'a>>,
    },
}

impl Body<'_> {
    fn is_setup(&self, names: &super::super::names::Names) -> bool {
        matches!(self, Self::Function(f, _) if matches!(f.name.as_str(), "setup_method" | "setUp") || names.declared(f).is_some_and(|declaration| declaration.autouse == Some(true)))
    }
}

impl<'a> Loader<'a> {
    pub(super) fn defer_function(&mut self, function: &'a StmtFunctionDef) {
        let defaults: Paths = function
            .parameters
            .iter_non_variadic_params()
            .filter_map(|param| {
                let paths = self.paths_for(param.default()?);
                Some((param.name().to_string(), paths))
            })
            .collect();
        if !self.in_class {
            self.functions.insert(
                function.name.to_string(),
                (function, defaults.clone(), self.frames.len()),
            );
        }
        self.deferred.push(Body::Function(function, defaults));
    }

    pub(super) fn call_helper(&mut self, name: &str, args: &ruff_python_ast::Arguments) {
        // Temporarily remove the callee to cut recursion. Bound repeated calls
        // across nested helpers just as we bound repeated loop analysis.
        if self.calls >= 256 {
            return;
        }
        let Some((function, defaults, depth)) = self.functions.remove(name) else {
            return;
        };
        self.calls += 1;
        let mut parameters = defaults.clone();
        for (param, value) in function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .zip(&args.args)
        {
            parameters.insert(param.name().to_string(), self.paths_for(value));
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
        }
        let deferred = std::mem::take(&mut self.deferred);
        let class = std::mem::take(&mut self.in_class);
        self.run_body(Body::Function(function, parameters));
        self.in_class = class;
        self.deferred = deferred;
        self.scope = saved;
        self.functions
            .insert(name.to_owned(), (function, defaults, depth));
    }

    pub(super) fn execute(&mut self, body: &'a [Stmt]) {
        self.visit_body(body);
        for item in std::mem::take(&mut self.deferred) {
            let saved = self.scope.clone();
            self.run_body(item);
            self.scope = saved;
        }
    }

    fn run_body(&mut self, item: Body<'a>) {
        match item {
            Body::Function(function, defaults) => {
                let outer = std::mem::take(&mut self.returns);
                let functions = self.functions.clone();
                self.frames.push(self.scope.clone());
                self.scope.paths.extend(defaults);
                self.execute(&function.body);
                self.scope
                    .merge(std::mem::replace(&mut self.returns, outer));
                self.frames.pop();
                self.functions = functions;
            }
            Body::Class {
                mut attributes,
                mut methods,
            } => {
                // Set up each class independently. Only instance attributes survive
                // setup, never its local bindings or a sibling test's assignments.
                methods.sort_by_key(|method| !method.is_setup(&self.names));
                for method in methods {
                    let setup = method.is_setup(&self.names);
                    let saved = self.scope.clone();
                    self.scope.attributes = attributes.clone();
                    self.run_body(method);
                    if setup {
                        attributes = std::mem::take(&mut self.scope.attributes);
                    }
                    self.scope = saved;
                }
            }
        }
    }
}
