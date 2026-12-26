use super::{deferred::Body, Loader, Paths};
use ruff_python_ast::Expr;
use std::collections::{BTreeMap, BTreeSet};

impl<'a> Loader<'a> {
    pub(super) fn fixture_marks(&self, decorators: &[ruff_python_ast::Decorator]) -> Vec<String> {
        let mut marks = Vec::new();
        for decorator in decorators {
            if let Some(call) = self.names.usefixtures(&decorator.expression) {
                for argument in &call.arguments.args {
                    if let Expr::StringLiteral(name) = argument {
                        marks.push(name.value.to_str().to_owned());
                    }
                }
            }
        }
        marks
    }

    // A module fixture may be declared after its consumers. Resolve its own
    // dependencies first, then expose values to tests and class fixtures.
    pub(super) fn seed_fixtures(&mut self, items: &[Body<'a>]) {
        let mut remaining = BTreeMap::<String, Vec<_>>::new();
        for item in items {
            if let Body::Function(f, _) = item {
                if let Some(name) = self.names.declared(f).and_then(|fixture| fixture.name) {
                    remaining.entry(name).or_default().push(item.clone());
                }
            }
        }
        self.module_fixtures = remaining.values().flatten().cloned().collect();
        while let Some(name) = remaining.iter().find_map(|(name, choices)| {
            choices
                .iter()
                .all(|item| match item {
                    Body::Function(f, _) => f
                        .parameters
                        .iter_non_variadic_params()
                        .all(|p| !remaining.contains_key(p.name().as_str())),
                    _ => true,
                })
                .then(|| name.clone())
        }) {
            for item in remaining.remove(&name).unwrap_or_default() {
                let saved = self.scope.clone();
                self.run_body(item);
                self.scope = saved;
            }
        }
    }

    pub(super) fn run_class(
        &mut self,
        attributes: Paths,
        methods: Vec<Body<'a>>,
        marks: Vec<String>,
    ) {
        let module_providers = self.providers.clone();
        let functions = self.functions.clone();
        self.functions.retain(|key, _| !key.starts_with("self."));
        for method in &methods {
            if let Body::Function(f, defaults) = method {
                self.functions
                    .entry(format!("self.{}", f.name))
                    .or_default()
                    .push((f, defaults.clone(), self.frames.len()));
            }
        }
        let offset = self.module_fixtures.len();
        let methods = self
            .module_fixtures
            .iter()
            .cloned()
            .chain(methods)
            .collect::<Vec<_>>();
        let mut providers = BTreeMap::<String, Vec<usize>>::new();
        let mut setup = Vec::new();
        let mut requests = vec![Vec::new(); methods.len()];
        for (index, method) in methods.iter().enumerate() {
            let Body::Function(f, _) = method else {
                continue;
            };
            if let Some(fixture) = self.names.declared(f) {
                if let Some(name) = fixture.name {
                    providers.entry(name).or_default().push(index);
                }
                if fixture.autouse != Some(false) {
                    setup.push(index);
                }
            } else if matches!(f.name.as_str(), "setup_method" | "setUp") {
                setup.push(index);
            }
            requests[index].extend(
                f.parameters
                    .iter_non_variadic_params()
                    .map(|p| p.name().to_string()),
            );
            requests[index].extend(self.fixture_marks(&f.decorator_list));
        }
        setup.extend(
            marks
                .iter()
                .filter_map(|name| providers.get(name))
                .flatten()
                .copied(),
        );
        // Give each method its own setup chain. Run dependencies before the
        // requesting fixture, and share instance attributes only within this chain.
        for index in offset..methods.len() {
            self.providers = module_providers.clone();
            let mut active = BTreeSet::new();
            let mut pending = vec![(index, false)];
            pending.extend(setup.iter().rev().map(|&i| (i, false)));
            let mut instance = attributes.clone();
            while let Some((i, ready)) = pending.pop() {
                if !ready {
                    if active.insert(i) {
                        pending.push((i, true));
                        pending.extend(
                            requests[i]
                                .iter()
                                .rev()
                                .filter_map(|n| providers.get(n))
                                .flatten()
                                .map(|&j| (j, false)),
                        );
                    }
                    continue;
                }
                let saved = self.scope.clone();
                self.scope.attributes = instance;
                self.run_body(methods[i].clone());
                instance = std::mem::take(&mut self.scope.attributes);
                self.scope = saved;
            }
        }
        self.providers = module_providers;
        self.functions = functions;
    }
}

impl Loader<'_> {
    pub(super) fn parametrize(
        &self,
        decorators: &[ruff_python_ast::Decorator],
        parameters: &mut Paths,
    ) {
        for decorator in decorators {
            let Expr::Call(call) = &decorator.expression else {
                continue;
            };
            if !self.named(&call.func, "pytest.mark.parametrize") {
                continue;
            }
            let (Some(names), Some(values)) = (
                call.arguments.find_argument("argnames", 0),
                call.arguments.find_argument("argvalues", 1),
            ) else {
                continue;
            };
            let names: Vec<_> = match names.value() {
                Expr::StringLiteral(s) => s.value.to_str().split(',').map(str::trim).collect(),
                value => elements(value)
                    .iter()
                    .filter_map(|item| match item {
                        Expr::StringLiteral(s) => Some(s.value.to_str()),
                        _ => None,
                    })
                    .collect(),
            };
            for row in elements(values.value()) {
                let fields = match row {
                    Expr::Call(param) if self.named(&param.func, "pytest.param") => {
                        param.arguments.args.as_ref()
                    }
                    _ if names.len() == 1 => std::slice::from_ref(row),
                    _ => elements(row),
                };
                for (name, field) in names.iter().zip(fields) {
                    parameters
                        .entry((*name).to_owned())
                        .or_default()
                        .extend(self.paths_for(field));
                }
            }
        }
    }
}

fn elements(expr: &Expr) -> &[Expr] {
    match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => std::slice::from_ref(expr),
    }
}
