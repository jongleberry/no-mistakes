use super::kafka_ts_frames::{referenced_symbol, unwrap_expr, Frame};
use super::kafka_ts_imports::{is_nest_kafka_client_name, ImportedKind};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind, TSType, TSTypeName};
use oxc_semantic::{Scoping, SymbolId};

pub(super) struct KafkaEnv<'a> {
    pub(super) scoping: &'a Scoping,
    pub(super) imports: FxHashMap<SymbolId, ImportedKind>,
    pub(super) kafka_types: FxHashSet<SymbolId>,
    pub(super) kafka_classes: FxHashSet<SymbolId>,
    pub(super) kafka_values: FxHashSet<SymbolId>,
    pub(super) kafka_fields: FxHashSet<(usize, bool, String)>,
}

impl<'a> KafkaEnv<'a> {
    pub(super) fn new(scoping: &'a Scoping, imports: FxHashMap<SymbolId, ImportedKind>) -> Self {
        Self {
            scoping,
            imports,
            kafka_types: FxHashSet::default(),
            kafka_classes: FxHashSet::default(),
            kafka_values: FxHashSet::default(),
            kafka_fields: FxHashSet::default(),
        }
    }

    pub(super) fn is_kafka_receiver(&self, expr: &Expression<'_>, frame: Option<Frame>) -> bool {
        self.is_kafka_expr(expr, frame)
    }

    pub(super) fn is_kafka_type(&self, ty: &TSType<'_>) -> bool {
        match ty {
            TSType::TSTypeReference(reference) => self.is_kafka_type_name(&reference.type_name),
            TSType::TSUnionType(union) => {
                let mut members = union.types.iter().filter(|m| {
                    !matches!(m, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_))
                });
                let Some(first) = members.next() else {
                    return false;
                };
                self.is_kafka_type(first) && members.all(|m| self.is_kafka_type(m))
            }
            TSType::TSParenthesizedType(inner) => self.is_kafka_type(&inner.type_annotation),
            _ => false,
        }
    }

    fn is_kafka_type_name(&self, name: &TSTypeName<'_>) -> bool {
        match name {
            TSTypeName::IdentifierReference(id) => {
                referenced_symbol(self.scoping, id).is_some_and(|sym| {
                    matches!(self.imports.get(&sym), Some(ImportedKind::KafkaClient))
                        || self.kafka_types.contains(&sym)
                        || self.kafka_classes.contains(&sym)
                })
            }
            TSTypeName::QualifiedName(qualified) => {
                let TSTypeName::IdentifierReference(left) = &qualified.left else {
                    return false;
                };
                self.is_ns_kafka_member(left, qualified.right.name.as_str())
            }
            TSTypeName::ThisExpression(_) => false,
        }
    }

    pub(super) fn is_kafka_ctor(&self, expr: &Expression<'_>) -> bool {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => referenced_symbol(self.scoping, id).is_some_and(|sym| {
                matches!(self.imports.get(&sym), Some(ImportedKind::KafkaClient))
                    || self.kafka_classes.contains(&sym)
            }),
            Expression::StaticMemberExpression(member) => match unwrap_expr(&member.object) {
                Expression::Identifier(obj) => {
                    self.is_ns_kafka_member(obj, member.property.name.as_str())
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn is_ns_kafka_member(
        &self,
        obj: &oxc_ast::ast::IdentifierReference<'_>,
        member: &str,
    ) -> bool {
        let Some(sym) = referenced_symbol(self.scoping, obj) else {
            return false;
        };
        match self.imports.get(&sym) {
            Some(ImportedKind::NestMicroservicesNs) => is_nest_kafka_client_name(member),
            Some(ImportedKind::KafkaPackageNs) => true,
            _ => false,
        }
    }

    pub(super) fn is_kafka_expr(&self, expr: &Expression<'_>, frame: Option<Frame>) -> bool {
        match expr {
            Expression::TSAsExpression(e) => return self.is_kafka_type(&e.type_annotation),
            Expression::TSTypeAssertion(e) => return self.is_kafka_type(&e.type_annotation),
            Expression::TSSatisfiesExpression(e) => return self.is_kafka_type(&e.type_annotation),
            Expression::ParenthesizedExpression(e) => {
                return self.is_kafka_expr(&e.expression, frame)
            }
            Expression::TSNonNullExpression(e) => return self.is_kafka_expr(&e.expression, frame),
            Expression::TSInstantiationExpression(e) => {
                return self.is_kafka_expr(&e.expression, frame);
            }
            _ => {}
        }
        match unwrap_expr(expr) {
            Expression::NewExpression(new_expr) => self.is_kafka_ctor(&new_expr.callee),
            Expression::CallExpression(call) => self.is_kafka_factory_call(call),
            Expression::Identifier(id) => referenced_symbol(self.scoping, id)
                .is_some_and(|sym| self.kafka_values.contains(&sym)),
            Expression::StaticMemberExpression(member) => {
                self.is_this_kafka_field(&member.object, member.property.name.as_str(), frame)
            }
            Expression::PrivateFieldExpression(member) => {
                self.is_this_kafka_field(&member.object, &format!("#{}", member.field.name), frame)
            }
            _ => false,
        }
    }

    fn is_this_kafka_field(
        &self,
        object: &Expression<'_>,
        name: &str,
        frame: Option<Frame>,
    ) -> bool {
        frame.is_some_and(|f| {
            matches!(unwrap_expr(object), Expression::ThisExpression(_))
                && self
                    .kafka_fields
                    .contains(&(f.class_idx, f.is_static, name.to_string()))
        })
    }

    fn is_kafka_factory_call(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(callee) = unwrap_expr(&call.callee) else {
            return false;
        };
        if callee.property.name != "create"
            || !self.is_nest_export(
                &callee.object,
                "ClientProxyFactory",
                ImportedKind::ClientProxyFactory,
            )
        {
            return false;
        }
        let Some(Expression::ObjectExpression(opts)) = call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .map(unwrap_expr)
        else {
            return false;
        };
        opts.properties.iter().any(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                static_property_key_name(&p.key).as_deref() == Some("transport")
                    && matches!(unwrap_expr(&p.value), Expression::StaticMemberExpression(m)
                        if m.property.name == "KAFKA"
                            && self.is_nest_export(&m.object, "Transport", ImportedKind::Transport))
            }
            ObjectPropertyKind::SpreadProperty(_) | ObjectPropertyKind::MethodProperty(_) => false,
        })
    }

    fn is_nest_export(&self, expr: &Expression<'_>, name: &str, kind: ImportedKind) -> bool {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => referenced_symbol(self.scoping, id)
                .is_some_and(|s| self.imports.get(&s) == Some(&kind)),
            Expression::StaticMemberExpression(m) if m.property.name == name => {
                matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id)
                if referenced_symbol(self.scoping, id).is_some_and(|s| {
                    self.imports.get(&s) == Some(&ImportedKind::NestMicroservicesNs)
                }))
            }
            _ => false,
        }
    }
}
