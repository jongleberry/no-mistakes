//! The calls and classes that may declare a worker, before their names resolve.
use super::{Binding, Index};
use crate::class_worker::{class_worker, ClassImports, ClassWorker};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use oxc_ast::ast::{Argument, Class, Expression};

/// A call, `new`, or class that may declare a worker.
pub(super) struct Candidate {
    pub scope: usize,
    pub callee: String,
    pub constructed: bool,
    /// Which argument is the processor, when no callee name has to resolve first.
    pub processor: Option<usize>,
    /// Local processor candidates, including either arm of a conditional.
    pub args: Vec<Vec<String>>,
    /// Where the declaration starts, which names the worker.
    pub start: u32,
}

impl Index {
    /// `new ns.Worker(...)` and `ns.createWorker(...)` are noted without a callee
    /// name, like a class worker.
    pub fn worker(
        &mut self,
        callee: &Expression<'_>,
        args: &[Argument<'_>],
        constructed: bool,
        (imports, roles): (&ClassImports, &QueueFactoryRoles),
        start: u32,
    ) {
        let (name, processor) = match callee {
            Expression::Identifier(id) if self.factories.contains_key(id.name.as_str()) => {
                (id.name.to_string(), None)
            }
            _ if constructed && imports.is_namespace_worker(callee) => (String::new(), Some(1)),
            _ if constructed => return,
            _ => match imports.namespace_worker_factory(callee, roles) {
                Some(processor) => (String::new(), Some(processor)),
                None => return,
            },
        };
        let args = args
            .iter()
            .map(|arg| {
                let mut names = Vec::new();
                if let Some(expr) = arg.as_expression() {
                    processor_names(expr, &mut names);
                }
                names
            })
            .collect();
        self.workers.push(Candidate {
            scope: self.scope,
            callee: name,
            constructed,
            processor,
            args,
            start,
        });
    }

    /// Notes a class worker. It has no callee, and its processor is the second of
    /// two arguments.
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
        // Only a `super(...)` call names a processor, and it is where the walk records
        // the worker.
        let mut start = class.span.start;
        let processor = match shape {
            Some(ClassWorker::Extends { super_call, .. }) => super_call
                .inspect(|call| start = call.span.start)
                .and_then(|call| call.arguments.get(1)?.as_expression())
                .and_then(|arg| match arg.get_inner_expression() {
                    Expression::Identifier(id) => Some(id.name.to_string()),
                    _ => None,
                }),
            Some(ClassWorker::Processor { .. }) => None,
            None => return,
        };
        self.workers.push(Candidate {
            scope: self.scope,
            callee: String::new(),
            constructed: true,
            processor: Some(1),
            args: vec![Vec::new(), processor.into_iter().collect()],
            start,
        });
    }
}

fn processor_names(expr: &Expression<'_>, names: &mut Vec<String>) {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => names.push(id.name.to_string()),
        Expression::ConditionalExpression(branch) => {
            processor_names(&branch.consequent, names);
            processor_names(&branch.alternate, names);
        }
        _ => {}
    }
}
