use super::{Loader, Paths};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Stmt, StmtFunctionDef};

pub(super) enum Body<'a> {
    Function(&'a StmtFunctionDef),
    Class {
        attributes: Paths,
        methods: Vec<Body<'a>>,
    },
}

impl Body<'_> {
    fn is_setup(&self) -> bool {
        matches!(self, Self::Function(f) if matches!(f.name.as_str(), "setup_method" | "setUp"))
    }
}

impl<'a> Loader<'a> {
    // Function bodies run after their enclosing namespace has initialized.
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
            Body::Function(function) => self.execute(&function.body),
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
