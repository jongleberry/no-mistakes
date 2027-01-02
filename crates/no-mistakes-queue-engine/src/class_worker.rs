//! The two ways a class declares a worker. The index pass and the queue pass
//! both ask here, so that they recognize the same class workers; only the queue
//! pass records them.
use crate::extract_helpers::{export_name, is_queue_package};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    CallExpression, Class, ClassElement, Decorator, Expression, Function, ImportDeclaration,
    ImportDeclarationSpecifier, MethodDefinitionKind, Statement,
};

pub(crate) const PROCESSOR_PACKAGE: &str = "@nestjs/bullmq";

pub(crate) enum ClassWorker<'p, 'a> {
    /// `extends Worker`, with the `super(...)` call of its constructor.
    Extends {
        heritage: &'p Expression<'a>,
        super_call: Option<&'p CallExpression<'a>>,
    },
    /// `@Processor(...)`, with its `process` method.
    Processor {
        decorator: &'p Decorator<'a>,
        arguments: &'p CallExpression<'a>,
        process: Option<&'p Function<'a>>,
    },
}

pub(crate) fn class_worker<'p, 'a>(
    class: &'p Class<'a>,
    is_worker: impl Fn(&Expression<'a>) -> bool,
    is_processor: impl Fn(&Expression<'a>) -> bool,
) -> Option<ClassWorker<'p, 'a>> {
    let decorated = class.decorators.iter().find_map(|decorator| {
        match decorator.expression.get_inner_expression() {
            Expression::CallExpression(call) if is_processor(&call.callee) => {
                Some((decorator, &**call))
            }
            _ => None,
        }
    });
    if let Some((decorator, arguments)) = decorated {
        return Some(ClassWorker::Processor {
            decorator,
            arguments,
            process: method(class, "process"),
        });
    }
    let heritage = &class.heritage.as_ref()?.expression;
    is_worker(heritage).then(|| ClassWorker::Extends {
        heritage,
        super_call: super_call(class),
    })
}

fn method<'p, 'a>(class: &'p Class<'a>, name: &str) -> Option<&'p Function<'a>> {
    class.body.body.iter().find_map(|element| match element {
        ClassElement::MethodDefinition(method)
            if !method.r#static
                && method.value.body.is_some()
                && static_property_key_name(&method.key).is_some_and(|key| key == name) =>
        {
            Some(&*method.value)
        }
        _ => None,
    })
}

/// The `super(...)` of the class's own constructor, not of a nested class.
fn super_call<'p, 'a>(class: &'p Class<'a>) -> Option<&'p CallExpression<'a>> {
    let body = class.body.body.iter().find_map(|element| match element {
        ClassElement::MethodDefinition(method)
            if method.kind == MethodDefinitionKind::Constructor =>
        {
            method.value.body.as_deref()
        }
        _ => None,
    })?;
    super_in(&body.statements)
}

/// `super(...)` as its own statement, also inside blocks, `if` and `try`.
fn super_in<'p, 'a>(statements: &'p [Statement<'a>]) -> Option<&'p CallExpression<'a>> {
    statements.iter().find_map(super_in_statement)
}

fn super_in_statement<'p, 'a>(statement: &'p Statement<'a>) -> Option<&'p CallExpression<'a>> {
    match statement {
        Statement::ExpressionStatement(statement) => match &statement.expression {
            Expression::CallExpression(call) if matches!(call.callee, Expression::Super(_)) => {
                Some(call)
            }
            _ => None,
        },
        Statement::BlockStatement(block) => super_in(&block.body),
        Statement::IfStatement(branch) => super_in_statement(&branch.consequent)
            .or_else(|| super_in_statement(branch.alternate.as_ref()?)),
        Statement::TryStatement(attempt) => super_in(&attempt.block.body),
        _ => None,
    }
}

/// What the index pass needs of the imports to recognize a class worker.
#[derive(Default)]
pub(crate) struct ClassImports {
    processors: FxHashSet<String>,
    processor_namespaces: FxHashSet<String>,
    queue_namespaces: FxHashSet<String>,
    namespaces: FxHashSet<String>,
}

impl ClassImports {
    pub fn note(&mut self, import: &ImportDeclaration<'_>) {
        let source = js_literal(&import.source);
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if source == PROCESSOR_PACKAGE
                        && export_name(&spec.imported) == "Processor" =>
                {
                    self.processors.insert(spec.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    let local = spec.local.name.to_string();
                    self.namespaces.insert(local.clone());
                    if source == PROCESSOR_PACKAGE {
                        self.processor_namespaces.insert(local);
                    } else if is_queue_package(&source) {
                        self.queue_namespaces.insert(local);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn is_processor(&self, callee: &Expression<'_>) -> bool {
        is_processor(
            callee,
            |name| self.processors.contains(name),
            |name| self.processor_namespaces.contains(name),
        )
    }

    /// `ns.Worker` on a namespace of a queue package.
    pub fn is_namespace_worker(&self, heritage: &Expression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = heritage.get_inner_expression() else {
            return false;
        };
        matches!(
            member.property.name.as_str(),
            "Worker" | "TestWorker" | "BroadcastWorker"
        ) && matches!(member.object.get_inner_expression(), Expression::Identifier(ns)
                if self.queue_namespaces.contains(ns.name.as_str()))
    }

    /// Processor argument index for `ns.createWorker(...)` on a namespace import.
    pub fn namespace_worker_factory(
        &self,
        callee: &Expression<'_>,
        roles: &QueueFactoryRoles,
    ) -> Option<usize> {
        let Expression::StaticMemberExpression(member) = callee.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(object) = member.object.get_inner_expression() else {
            return None;
        };
        if !self.namespaces.contains(object.name.as_str()) {
            return None;
        }
        let callee = member.property.name.as_str();
        roles
            .worker
            .iter()
            .find(|spec| spec.callee == callee)
            .map(|spec| spec.processor)
    }
}

/// `Processor` or `ns.Processor`, as the caller knows the two names.
pub(crate) fn is_processor(
    callee: &Expression<'_>,
    named: impl Fn(&str) -> bool,
    namespace: impl Fn(&str) -> bool,
) -> bool {
    match callee.get_inner_expression() {
        Expression::Identifier(id) => named(id.name.as_str()),
        Expression::StaticMemberExpression(member) => {
            member.property.name == "Processor"
                && matches!(member.object.get_inner_expression(), Expression::Identifier(ns)
                    if namespace(ns.name.as_str()))
        }
        _ => false,
    }
}
