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
    pub args: Vec<Vec<(u32, String)>>,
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
        if !self.enabled {
            return;
        }
        let (name, processor) = match callee {
            Expression::Identifier(id)
                if matches!(
                    self.factories.get(id.name.as_str()),
                    Some(Binding::Factory(_) | Binding::Constructor)
                ) =>
            {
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
        let mut names = Vec::new();
        match shape {
            Some(ClassWorker::Extends {
                super_call: Some(call),
                ..
            }) => {
                start = call.span.start;
                if let Some(expr) = call.arguments.get(1).and_then(Argument::as_expression) {
                    processor_names(expr, &mut names);
                }
            }
            Some(_) => {}
            None => return,
        }
        self.workers.push(Candidate {
            scope: self.scope,
            callee: String::new(),
            constructed: true,
            processor: Some(1),
            args: vec![Vec::new(), names],
            start,
        });
    }
}

fn processor_names(expr: &Expression<'_>, names: &mut Vec<(u32, String)>) {
    if let Some(pair) = crate::extract_visitor::arms(expr) {
        for arm in pair {
            processor_names(arm, names);
        }
    } else if let Expression::Identifier(id) = expr.get_inner_expression() {
        names.push((id.span.start, id.name.to_string()));
    }
}

/// Resolve names in the initializer's scope, even if the worker shadows them.
pub(super) struct Choice {
    pub scope: usize,
    pub names: Vec<(u32, String)>,
    pub inline: Vec<oxc_span::Span>,
}

impl Choice {
    pub fn new(scope: usize, expr: &Expression<'_>) -> Self {
        let mut choice = Self {
            scope,
            names: Vec::new(),
            inline: Vec::new(),
        };
        choice.collect(expr);
        choice
    }

    fn collect(&mut self, expr: &Expression<'_>) {
        use oxc_span::GetSpan;
        if let Some(pair) = crate::extract_visitor::arms(expr) {
            for arm in pair {
                self.collect(arm);
            }
        } else if expr.get_inner_expression().is_function() {
            self.inline.push(expr.get_inner_expression().span());
        } else {
            processor_names(expr, &mut self.names);
        }
    }
}
