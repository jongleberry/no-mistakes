//! A configured factory's imported calls own the queue sites. Match the
//! implementation by parameter binding, so other work in its body stays visible.
use super::QueueVisitor;
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Argument, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters, Program,
    Statement, VariableDeclarationKind,
};
type Pair = (u32, u32);
pub(crate) struct Forwarding {
    pub(crate) name: String,
    worker: Option<Pair>,
    enqueue: Option<Pair>,
    params: Vec<Option<u32>>,
    pub(super) options_default: bool,
}
pub(crate) fn implementations(
    program: &Program<'_>,
    roles: &QueueFactoryRoles,
) -> FxHashMap<u32, Forwarding> {
    let mut factories = FxHashMap::default();
    if roles.worker.is_empty() && roles.enqueue.is_empty() {
        return factories;
    }
    let mut record = |name: &str, start, params: &FormalParameters<'_>| {
        let worker = roles
            .worker
            .iter()
            .find(|role| role.callee == name)
            .and_then(|role| pair(params, role.name, role.processor));
        let enqueue = roles
            .enqueue
            .iter()
            .find(|role| role.callee == name)
            .and_then(|role| role.positional())
            .and_then(|(queue, job, _)| pair(params, queue, job));
        if worker.is_some() || enqueue.is_some() {
            factories.insert(
                start,
                Forwarding {
                    name: name.to_owned(),
                    worker,
                    enqueue,
                    options_default: params.items.get(2).is_some_and(|p| p.initializer.is_some()),
                    params: params
                        .items
                        .iter()
                        .map(|param| {
                            param
                                .pattern
                                .get_binding_identifier()
                                .map(|id| id.span.start)
                        })
                        .collect(),
                },
            );
        }
    };
    let mut listed = std::collections::HashSet::new();
    for statement in &program.body {
        if let Statement::ExportNamedDeclaration(export) = statement {
            listed.extend(
                export
                    .specifiers
                    .iter()
                    .map(|s| crate::extract_helpers::export_name(&s.local)),
            );
        }
    }
    for statement in &program.body {
        let direct = matches!(statement, Statement::ExportDeclaration(_));
        let declaration = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(func) = &export.declaration
                {
                    let name = func.id.as_ref().map_or("default", |id| id.name.as_str());
                    record(name, func.span.start, &func.params);
                }
                continue;
            }
            _ => {
                let Some(decl) = statement.as_declaration() else {
                    continue;
                };
                decl
            }
        };
        match declaration {
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = func
                    .id
                    .as_ref()
                    .filter(|id| direct || listed.contains(id.name.as_str()))
                {
                    record(&id.name, func.span.start, &func.params);
                }
            }
            Declaration::VariableDeclaration(var) if var.kind == VariableDeclarationKind::Const => {
                for decl in &var.declarations {
                    let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init)
                    else {
                        continue;
                    };
                    if !direct && !listed.contains(id.name.as_str()) {
                        continue;
                    }
                    match init.get_inner_expression() {
                        Expression::ArrowFunctionExpression(f) => {
                            record(&id.name, f.span.start, &f.params);
                        }
                        Expression::FunctionExpression(f) => {
                            record(&id.name, f.span.start, &f.params);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    factories
}
fn pair(params: &FormalParameters<'_>, first: usize, second: usize) -> Option<Pair> {
    let at = |index: usize| {
        Some(
            params
                .items
                .get(index)?
                .pattern
                .get_binding_identifier()?
                .span
                .start,
        )
    };
    Some((at(first)?, at(second)?))
}

impl QueueVisitor<'_> {
    // Any other use can be a call through a local alias or a callback.
    pub(super) fn note_factory_reference(&mut self, name: &str) {
        if self.enqueue_factories.contains_key(name)
            || self.worker_factories.contains_key(name)
            || self.forwarding.values().any(|factory| factory.name == name)
        {
            self.facts
                .forwarding
                .uses
                .entry(name.to_owned())
                .or_default()
                .references += 1;
        }
    }

    pub(super) fn forwards_worker(&self, args: &[Argument<'_>]) -> bool {
        self.current_factory()
            .and_then(|factory| factory.worker)
            .is_some_and(|(name, processor)| {
                self.forwards(args.first().and_then(Argument::as_expression), name)
                    && self.forwards(args.get(1).and_then(Argument::as_expression), processor)
            })
    }

    pub(super) fn forwards_enqueue(&self, object: &Expression<'_>, args: &[Argument<'_>]) -> bool {
        self.current_factory()
            .and_then(|factory| factory.enqueue)
            .is_some_and(|(queue, job)| {
                self.forwards(Some(object), queue)
                    && self.forwards(args.first().and_then(Argument::as_expression), job)
            })
    }

    pub(super) fn current_factory(&self) -> Option<&Forwarding> {
        self.forwarding.get(self.function_stack.last()?)
    }

    pub(super) fn forwarded_parameter_index(&self, expr: Option<&Expression<'_>>) -> Option<usize> {
        let factory = self.current_factory()?;
        let Expression::Identifier(id) = expr?.get_inner_expression() else {
            return None;
        };
        let binding = self.lexical_binding(&id.name, id.span.start)?;
        let index = factory
            .params
            .iter()
            .position(|parameter| *parameter == Some(binding.resolve_at))?;
        (!self.object_bindings.is_mutated(binding.resolve_at)).then_some(index)
    }

    fn forwards(&self, expr: Option<&Expression<'_>>, parameter: u32) -> bool {
        matches!(expr.map(Expression::get_inner_expression), Some(Expression::Identifier(id))
            if self.lexical_binding(&id.name, id.span.start)
                .is_some_and(|binding| binding.resolve_at == parameter)
                && !self.object_bindings.is_mutated(parameter))
    }
}
