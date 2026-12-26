use super::{Bindings, Loader, Paths};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Stmt, StmtFunctionDef};

#[derive(Clone)]
pub(super) enum Body<'a> {
    Function(&'a StmtFunctionDef, Paths, Option<Box<Bindings>>),
    Class {
        attributes: Paths,
        methods: Vec<Body<'a>>,
    },
}

impl Body<'_> {
    fn is_setup(&self) -> bool {
        matches!(self, Self::Function(f, _, _) if matches!(f.name.as_str(), "setup_method" | "setUp"))
    }
}

impl<'a> Loader<'a> {
    pub(super) fn defer_function(&mut self, function: &'a StmtFunctionDef) {
        let defaults = function
            .parameters
            .iter_non_variadic_params()
            .filter_map(|param| {
                let paths = self.paths_for(param.default()?);
                Some((param.name().to_string(), paths))
            })
            .collect();
        self.deferred.push(Body::Function(function, defaults, None));
    }

    // A helper may run immediately and again after module initialization.
    pub(super) fn capture_call(&mut self, name: &str) {
        for item in self.deferred.iter_mut().rev() {
            if let Body::Function(function, _, calls) = item {
                if function.name.as_str() == name {
                    calls
                        .get_or_insert_with(Default::default)
                        .merge(self.scope.clone());
                    break;
                }
            }
        }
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
            Body::Function(function, defaults, calls) => {
                if let Some(bindings) = calls {
                    self.scope.merge(*bindings);
                }
                self.scope.paths.extend(defaults);
                self.execute(&function.body);
            }
            Body::Class {
                mut attributes,
                mut methods,
            } => {
                // Set up each class independently. Only instance attributes survive
                // setup, never its local bindings or a sibling test's assignments.
                methods.sort_by_key(|method| !method.is_setup());
                for method in methods {
                    let setup = method.is_setup();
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
