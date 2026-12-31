use super::kafka_ts_bindings::{merge_status, KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{referenced_symbol, unwrap_expr, Frame};
use super::kafka_ts_imports::ImportedKind;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind, TSType};

const HTTP_CHAIN_METHODS: &[&str] = &[
    "status",
    "code",
    "header",
    "headers",
    "type",
    "cookie",
    "redirect",
    "setHeader",
    "contentType",
    "json",
    "end",
];

impl KafkaEnv<'_> {
    pub(super) fn classify_expr(
        &self,
        expr: &Expression<'_>,
        frame: Option<Frame>,
    ) -> ReceiverStatus {
        match expr {
            Expression::TSAsExpression(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame)
            }
            Expression::TSTypeAssertion(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame)
            }
            Expression::TSSatisfiesExpression(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame)
            }
            Expression::ParenthesizedExpression(e) => {
                return self.classify_expr(&e.expression, frame)
            }
            Expression::TSNonNullExpression(e) => return self.classify_expr(&e.expression, frame),
            Expression::TSInstantiationExpression(e) => {
                return self.classify_expr(&e.expression, frame)
            }
            _ => {}
        }
        match unwrap_expr(expr) {
            Expression::NewExpression(new_expr) => self.classify_ctor(&new_expr.callee),
            Expression::CallExpression(call) => self.classify_call(call, frame),
            Expression::Identifier(id) => self.classify_ident(id),
            Expression::StaticMemberExpression(m)
                if matches!(unwrap_expr(&m.object), Expression::ThisExpression(_)) =>
            {
                self.classify_this_field(frame, m.property.name.as_str())
            }
            Expression::StaticMemberExpression(m) => match self.classify_expr(&m.object, frame) {
                ReceiverStatus::Unanalyzable => ReceiverStatus::Unanalyzable,
                _ => ReceiverStatus::NotKafka,
            },
            Expression::PrivateFieldExpression(m)
                if matches!(unwrap_expr(&m.object), Expression::ThisExpression(_)) =>
            {
                self.classify_this_field(frame, &format!("#{}", m.field.name))
            }
            _ => ReceiverStatus::NotKafka,
        }
    }

    fn classify_asserted(
        &self,
        ty: &TSType<'_>,
        inner: &Expression<'_>,
        frame: Option<Frame>,
    ) -> ReceiverStatus {
        merge_status(
            Some(self.classify_type(ty)),
            self.classify_expr(inner, frame),
        )
    }

    fn classify_ident(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> ReceiverStatus {
        let Some(sym) = referenced_symbol(self.scoping, id) else {
            return ReceiverStatus::NotKafka;
        };
        if let Some(&s) = self.value_status.get(&sym) {
            return s;
        }
        match self.imports.get(&sym) {
            Some(ImportedKind::KafkaClient | ImportedKind::KafkaPackageNs) => ReceiverStatus::Kafka,
            Some(ImportedKind::UnknownImport | ImportedKind::ClientProxy) => {
                ReceiverStatus::Unanalyzable
            }
            _ => ReceiverStatus::NotKafka,
        }
    }

    fn classify_this_field(&self, frame: Option<Frame>, name: &str) -> ReceiverStatus {
        let Some(frame) = frame else {
            return ReceiverStatus::NotKafka;
        };
        let mut cur = frame.class_idx;
        for _ in 0..16 {
            if let Some(&s) = self
                .field_status
                .get(&(cur, frame.is_static, name.to_string()))
            {
                return s;
            }
            if let Some(&parent) = self.class_parent.get(&cur) {
                cur = parent;
                continue;
            }
            if self.class_has_external_base.contains(&cur) {
                return ReceiverStatus::Unanalyzable;
            }
            return ReceiverStatus::NotKafka;
        }
        ReceiverStatus::NotKafka
    }

    fn classify_call(&self, call: &CallExpression<'_>, frame: Option<Frame>) -> ReceiverStatus {
        if let Some(status) = self.classify_factory_call(call) {
            return status;
        }
        match unwrap_expr(&call.callee) {
            Expression::Identifier(id) => match self.classify_ident(id) {
                ReceiverStatus::Unanalyzable => ReceiverStatus::Unanalyzable,
                _ => ReceiverStatus::NotKafka,
            },
            Expression::StaticMemberExpression(m)
                if !HTTP_CHAIN_METHODS.contains(&m.property.name.as_str()) =>
            {
                if self.classify_expr(&m.object, frame) == ReceiverStatus::Unanalyzable {
                    ReceiverStatus::Unanalyzable
                } else {
                    ReceiverStatus::NotKafka
                }
            }
            _ => ReceiverStatus::NotKafka,
        }
    }

    fn classify_factory_call(&self, call: &CallExpression<'_>) -> Option<ReceiverStatus> {
        let Expression::StaticMemberExpression(callee) = unwrap_expr(&call.callee) else {
            return None;
        };
        if callee.property.name != "create"
            || !self.is_nest_export(
                &callee.object,
                "ClientProxyFactory",
                ImportedKind::ClientProxyFactory,
            )
        {
            return None;
        }
        let Some(Expression::ObjectExpression(opts)) = call
            .arguments
            .first()
            .and_then(|a| a.as_expression())
            .map(unwrap_expr)
        else {
            return Some(ReceiverStatus::Unanalyzable);
        };
        for prop in &opts.properties {
            let ObjectPropertyKind::ObjectProperty(p) = prop else {
                if matches!(prop, ObjectPropertyKind::SpreadProperty(_)) {
                    return Some(ReceiverStatus::Unanalyzable);
                }
                continue;
            };
            if static_property_key_name(&p.key).as_deref() != Some("transport") {
                continue;
            }
            if let Expression::StaticMemberExpression(m) = unwrap_expr(&p.value) {
                if self.is_nest_export(&m.object, "Transport", ImportedKind::Transport) {
                    return Some(if m.property.name == "KAFKA" {
                        ReceiverStatus::Kafka
                    } else {
                        ReceiverStatus::NotKafka
                    });
                }
            }
            return Some(ReceiverStatus::Unanalyzable);
        }
        Some(ReceiverStatus::Unanalyzable)
    }

    fn is_nest_export(&self, expr: &Expression<'_>, name: &str, kind: ImportedKind) -> bool {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => referenced_symbol(self.scoping, id)
                .is_some_and(|s| self.imports.get(&s) == Some(&kind)),
            Expression::StaticMemberExpression(m) if m.property.name == name => {
                matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id)
                if referenced_symbol(self.scoping, id).is_some_and(|s| self.imports.get(&s) == Some(&ImportedKind::NestMicroservicesNs)))
            }
            _ => false,
        }
    }
}
