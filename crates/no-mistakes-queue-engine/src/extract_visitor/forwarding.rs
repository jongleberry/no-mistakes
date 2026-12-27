//! A configured factory's imported calls own the queue sites. Match the
//! implementation by parameter binding, so other work in its body stays visible.
use super::QueueVisitor;
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Argument, Declaration, Expression, FormalParameters, Program, Statement,
    VariableDeclarationKind,
};

type Pair = (u32, u32);

pub(crate) struct Forwarding {
    worker: Option<Pair>,
    enqueue: Option<Pair>,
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
            factories.insert(start, Forwarding { worker, enqueue });
        }
    };
    for statement in &program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        match &export.declaration {
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    record(&id.name, func.span.start, &func.params);
                }
            }
            Declaration::VariableDeclaration(var) if var.kind == VariableDeclarationKind::Const => {
                for decl in &var.declarations {
                    let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init)
                    else {
                        continue;
                    };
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

    fn current_factory(&self) -> Option<&Forwarding> {
        self.forwarding.get(self.function_stack.last()?)
    }

    fn forwards(&self, expr: Option<&Expression<'_>>, parameter: u32) -> bool {
        matches!(expr.map(Expression::get_inner_expression), Some(Expression::Identifier(id))
            if self.lexical_binding(&id.name, id.span.start)
                .is_some_and(|binding| binding.resolve_at == parameter)
                && !self.object_bindings.is_mutated(parameter))
    }
}
