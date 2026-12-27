use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_span::Span;

#[path = "extract_factory_index_candidates.rs"]
mod candidates;
use candidates::Candidate;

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
    workers: Vec<Candidate>,
}

impl Index {
    pub(super) fn processor_spans(mut self) -> Vec<(u32, u32, u32)> {
        self.invalidate_writes();
        let mut spans: FxHashMap<(u32, u32), Vec<u32>> = FxHashMap::default();
        for Candidate {
            scope,
            callee,
            constructed,
            processor,
            args,
            start,
        } in &self.workers
        {
            let processor = match (
                self.factories
                    .get(callee)
                    .copied()
                    .unwrap_or(Binding::Other),
                constructed,
            ) {
                (Binding::Factory(processor), false) => processor,
                (Binding::Constructor, true) => 1,
                _ => match processor {
                    Some(processor) => *processor,
                    None => continue,
                },
            };
            if let Some(Some(name)) = args.get(processor) {
                if let Binding::Callable(span) = self.lookup(*scope, name) {
                    spans
                        .entry((span.start, span.end))
                        .or_default()
                        .push(*start);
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

pub(super) type ProcessorConsts<'a> = FxHashMap<oxc_syntax::symbol::SymbolId, &'a Expression<'a>>;

impl Index {
    // Index before visiting workers, since a function can close over a later const.
    pub(super) fn note_const<'a>(
        &mut self,
        values: &mut ProcessorConsts<'a>,
        decl: &'a VariableDeclarator<'a>,
    ) {
        let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) else {
            return;
        };
        let init = init.get_inner_expression();
        if let Some(symbol) = id.symbol_id.get() {
            values.insert(symbol, init);
        }
        let span = match init {
            Expression::ArrowFunctionExpression(func) => func.span,
            Expression::FunctionExpression(func) => func.span,
            _ => return,
        };
        self.insert(id.name.as_str(), Binding::Callable(span));
    }
}
