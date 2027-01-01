//! What a field value or type annotation says about queues.
use crate::extract_helpers::{export_name, is_queue_package};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_analysis::ts_queues::object_bindings::{ObjectBinding, ObjectBindings};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{Expression, TSType, TSTypeName};
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Queue,
    Flow,
    /// An alias that ends in an import, or a member of one. Only cross-file
    /// resolution can tell whether it is a queue.
    Imported,
    Other,
}

/// Local names of the imports that matter.
#[derive(Default)]
pub(super) struct Names<'a> {
    pub scope: Option<&'a oxc_semantic::Scoping>,
    pub requires: no_mistakes_ts_facts::commonjs::Requires<'a>,
    pub(super) broadcast: super::broadcast::BroadcastTypes,
    pub queues: FxHashSet<String>,
    pub flows: FxHashSet<String>,
    pub factories: FxHashSet<String>,
    pub imports: FxHashSet<String>,
}

const MAX_ALIASES: u8 = 8;

impl Names<'_> {
    /// The kind of value that `note_variable` would see for a variable.
    pub fn kind(&self, value: &Expression<'_>, bindings: &ObjectBindings<'_>, depth: u8) -> Kind {
        match value {
            Expression::NewExpression(new_expr) => match &new_expr.callee {
                callee
                    if self.requires.resolve(callee).is_some_and(|(source, name)| {
                        crate::extract_helpers::is_queue_package(&source)
                            && crate::extract_helpers::is_queue_class(&source, &name)
                    }) =>
                {
                    Kind::Queue
                }
                callee if self.broadcast.namespace_constructor(callee, self.scope) => Kind::Queue,
                Expression::Identifier(id) if self.queues.contains(id.name.as_str()) => Kind::Queue,
                Expression::Identifier(id) if self.flows.contains(id.name.as_str()) => Kind::Flow,
                _ => Kind::Other,
            },
            Expression::CallExpression(call) => match &call.callee {
                Expression::Identifier(id) if self.factories.contains(id.name.as_str()) => {
                    Kind::Queue
                }
                _ => Kind::Other,
            },
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                match ObjectBinding::in_scope(bindings.named(name), name, id.span.start) {
                    Some(binding) => match binding.init {
                        Some(init) if depth < MAX_ALIASES => {
                            match self.kind(init.get_inner_expression(), bindings, depth + 1) {
                                // A variable alias of a flow producer is not tracked.
                                Kind::Flow => Kind::Other,
                                kind => kind,
                            }
                        }
                        _ => Kind::Other,
                    },
                    None if self.imports.contains(name) => Kind::Imported,
                    None => Kind::Other,
                }
            }
            Expression::StaticMemberExpression(member) => match &member.object {
                Expression::Identifier(id)
                    if self.imports.contains(id.name.as_str())
                        && bindings.lookup(&id.name, id.span.start).is_none() =>
                {
                    Kind::Imported
                }
                _ => Kind::Other,
            },
            _ => Kind::Other,
        }
    }

    /// A known collection or a plain method implementation can share a
    /// queue method name. A shadowed constructor is not a built-in.
    pub fn ordinary(&self, value: &Expression<'_>, bindings: &ObjectBindings<'_>) -> bool {
        use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
        use oxc_ast::ast::ObjectPropertyKind;
        match value.get_inner_expression() {
            Expression::NewExpression(new) => {
                let Expression::Identifier(id) = new.callee.get_inner_expression() else {
                    return false;
                };
                let name = id.name.as_str();
                matches!(name, "Set" | "Map" | "WeakSet" | "WeakMap")
                    && !self.imports.contains(name)
                    && ObjectBinding::in_scope(bindings.named(name), name, id.span.start).is_none()
            }
            Expression::ObjectExpression(obj) => matches!(obj.properties.as_slice(),
                [ObjectPropertyKind::MethodProperty(method)]
                if !method.key.is_computed() && matches!(static_property_key_name(&method.key).as_deref(), Some("add" | "publish"))),
            _ => false,
        }
    }

    /// Whether any branch of the value constructs a queue.
    pub fn constructs(&self, value: &Expression<'_>, bindings: &ObjectBindings<'_>) -> bool {
        match value.get_inner_expression() {
            Expression::LogicalExpression(logical) => {
                self.constructs(&logical.left, bindings)
                    || self.constructs(&logical.right, bindings)
            }
            Expression::ConditionalExpression(conditional) => {
                self.constructs(&conditional.consequent, bindings)
                    || self.constructs(&conditional.alternate, bindings)
            }
            value @ (Expression::NewExpression(_)
            | Expression::CallExpression(_)
            | Expression::Identifier(_)) => self.kind(value, bindings, 0) == Kind::Queue,
            _ => false,
        }
    }

    /// `Queue`, `Queue<T>`, and unions of it with `null` or `undefined`.
    pub fn is_queue_type(&self, annotation: &TSType<'_>) -> bool {
        match annotation {
            TSType::TSTypeReference(reference) => matches!(
                &reference.type_name,
                TSTypeName::IdentifierReference(id) if self.queues.contains(id.name.as_str())
            ),
            TSType::TSUnionType(union) => {
                let mut members = union.types.iter().filter(|member| {
                    !matches!(
                        member,
                        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)
                    )
                });
                members
                    .next()
                    .is_some_and(|member| self.is_queue_type(member))
                    && members.next().is_none()
            }
            TSType::TSParenthesizedType(inner) => self.is_queue_type(&inner.type_annotation),
            _ => false,
        }
    }
}

/// The imports that decide whether a field value is a queue.
impl Names<'_> {
    pub(super) fn collect(
        &mut self,
        program: &Program<'_>,
        roles: &QueueFactoryRoles,
        factory_names: &[String],
    ) {
        for statement in &program.body {
            if let Statement::VariableDeclaration(decl) = statement {
                self.requires.register(decl);
            }
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
            let queue_package = is_queue_package(source.as_ref());
            for specifier in import.specifiers.iter().flatten() {
                if source == "glide-mq" {
                    self.broadcast.import(specifier);
                }
                let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier else {
                    // A default or namespace import may hold a queue.
                    self.imports.insert(specifier.local().name.to_string());
                    continue;
                };
                let imported = export_name(&specifier.imported);
                let local = specifier.local.name.to_string();
                if queue_package {
                    match imported.as_str() {
                        name if crate::extract_helpers::is_queue_class(&source, name) => {
                            self.queues.insert(local.clone());
                        }
                        "FlowProducer" => {
                            self.flows.insert(local.clone());
                        }
                        _ => {}
                    }
                }
                if roles.queue.iter().any(|role| role.callee == imported)
                    || factory_names.contains(&imported)
                {
                    self.factories.insert(local.clone());
                }
                self.imports.insert(local);
            }
        }
    }
}
