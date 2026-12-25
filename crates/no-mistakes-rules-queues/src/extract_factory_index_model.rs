use crate::class_worker::{class_worker, ClassImports, ClassWorker};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Argument, BindingIdentifier, Class, Expression, VariableDeclaration};
use oxc_ast_visit::Visit;
use oxc_span::Span;

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Other,
    Callable(Span),
    Factory(usize),
    Constructor,
}

#[derive(Default)]
pub(super) struct Index {
    pub scopes: Vec<FxHashMap<String, Binding>>,
    pub factories: FxHashMap<String, Binding>,
    pub parents: Vec<usize>,
    pub var_scopes: Vec<bool>,
    pub scope: usize,
    pub immutable: bool,
    pub writes: Vec<(usize, String)>,
    pub workers: Vec<(usize, usize, Vec<Option<String>>)>,
}

impl Index {
    pub(super) fn processor_spans(mut self) -> Vec<(u32, u32, usize)> {
        self.invalidate_writes();
        let mut spans: FxHashMap<(u32, u32), Vec<usize>> = FxHashMap::default();
        for (worker_index, (scope, processor, args)) in self.workers.iter().enumerate() {
            if let Some(Some(name)) = args.get(*processor) {
                if let Binding::Callable(span) = self.lookup(*scope, name) {
                    spans
                        .entry((span.start, span.end))
                        .or_default()
                        .push(worker_index);
                }
            }
        }
        // A shared callable cannot be assigned one enclosing worker soundly.
        let mut spans: Vec<_> = spans
            .into_iter()
            .filter_map(|((start, end), workers)| {
                (workers.len() == 1).then(|| (start, end, workers[0]))
            })
            .collect();
        spans.sort_unstable();
        spans
    }

    pub fn insert(&mut self, name: &str, binding: Binding) {
        let bindings = &mut self.scopes[self.scope];
        let binding = if matches!(bindings.get(name), Some(Binding::Callable(_))) {
            Binding::Other
        } else {
            binding
        };
        bindings.insert(name.to_string(), binding);
    }

    pub fn lookup(&self, mut scope: usize, name: &str) -> Binding {
        loop {
            if let Some(binding) = self.scopes[scope].get(name) {
                return *binding;
            }
            if scope == 0 {
                return Binding::Other;
            }
            scope = self.parents[scope];
        }
    }

    /// Records every worker site in the order the queue pass visits it.
    pub(super) fn worker(
        &mut self,
        callee: &Expression<'_>,
        args: &[Argument<'_>],
        constructed: bool,
        imports: &ClassImports,
        roles: &QueueFactoryRoles,
    ) {
        let processor = match (callee.get_inner_expression(), constructed) {
            (Expression::Identifier(id), false) => match self.factories.get(id.name.as_str()) {
                Some(Binding::Factory(processor)) => *processor,
                _ => return,
            },
            (Expression::Identifier(id), true) => match self.factories.get(id.name.as_str()) {
                Some(Binding::Constructor) => 1,
                _ => return,
            },
            (callee, false) => match imports.namespace_worker_factory(callee, roles) {
                Some(processor) => processor,
                None => return,
            },
            (callee, true) if imports.is_namespace_worker(callee) => 1,
            _ => return,
        };
        let args = args
            .iter()
            .map(|arg| match arg.as_expression()?.get_inner_expression() {
                Expression::Identifier(id) => Some(id.name.to_string()),
                _ => None,
            })
            .collect();
        self.workers.push((self.scope, processor, args));
    }

    pub fn hoist_variables(&mut self, declaration: &VariableDeclaration<'_>) {
        struct Names(Vec<String>);
        impl<'a> Visit<'a> for Names {
            fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
                self.0.push(id.name.to_string());
            }
        }
        let mut names = Names(Vec::new());
        for declarator in &declaration.declarations {
            names.visit_binding_pattern(&declarator.id);
        }
        let mut scope = self.scope;
        while scope != 0 && !self.var_scopes[scope] {
            scope = self.parents[scope];
        }
        for name in names.0 {
            self.scopes[scope].insert(name, Binding::Other);
        }
    }

    pub fn invalidate_writes(&mut self) {
        for (mut scope, name) in std::mem::take(&mut self.writes) {
            loop {
                if let Some(binding) = self.scopes[scope].get_mut(&name) {
                    *binding = Binding::Other;
                    break;
                }
                if scope == 0 {
                    break;
                }
                scope = self.parents[scope];
            }
        }
    }
}

impl Index {
    /// Counts a class worker where the queue pass records it: before its body.
    /// It has no callee, and its processor is the second of two arguments.
    pub fn note_class_worker(&mut self, class: &Class<'_>, imports: &ClassImports) {
        let shape = class_worker(
            class,
            |heritage| match heritage.get_inner_expression() {
                Expression::Identifier(id) => matches!(
                    self.factories.get(id.name.as_str()),
                    Some(Binding::Constructor)
                ),
                _ => imports.is_namespace_worker(heritage),
            },
            |callee| imports.is_processor(callee),
        );
        let processor = match shape {
            Some(ClassWorker::Extends { super_call, .. }) => super_call
                .and_then(|call| call.arguments.get(1)?.as_expression())
                .and_then(|arg| match arg.get_inner_expression() {
                    Expression::Identifier(id) => Some(id.name.to_string()),
                    _ => None,
                }),
            Some(ClassWorker::Processor { .. }) => None,
            None => return,
        };
        let args = vec![None, processor];
        self.workers.push((self.scope, 1, args));
    }
}
