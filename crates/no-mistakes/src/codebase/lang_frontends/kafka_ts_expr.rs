use super::kafka_ts_bindings::{merge_status, KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{referenced_symbol, unwrap_expr, Frame};
use super::kafka_ts_imports::ImportedKind;
use super::kafka_ts_packages::{is_http_reply_chain, NON_KAFKA_GLOBALS};
use oxc_ast::ast::{CallExpression, Expression, TSType};

impl KafkaEnv<'_> {
    pub(super) fn classify_expr(
        &self,
        expr: &Expression<'_>,
        frame: Option<Frame>,
    ) -> ReceiverStatus {
        match expr {
            Expression::TSAsExpression(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame);
            }
            Expression::TSTypeAssertion(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame);
            }
            Expression::TSSatisfiesExpression(e) => {
                return self.classify_asserted(&e.type_annotation, &e.expression, frame);
            }
            Expression::ParenthesizedExpression(e) => {
                return self.classify_expr(&e.expression, frame);
            }
            Expression::TSNonNullExpression(e) => return self.classify_expr(&e.expression, frame),
            Expression::TSInstantiationExpression(e) => {
                return self.classify_expr(&e.expression, frame);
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

            Expression::PrivateFieldExpression(m)
                if matches!(unwrap_expr(&m.object), Expression::ThisExpression(_)) =>
            {
                self.classify_this_field(frame, &format!("#{}", m.field.name))
            }
            Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_) => ReceiverStatus::NotKafka,
            _ => ReceiverStatus::Unanalyzable,
        }
    }

    fn classify_asserted(
        &self,
        ty: &TSType<'_>,
        inner: &Expression<'_>,
        frame: Option<Frame>,
    ) -> ReceiverStatus {
        let (t, e) = (self.classify_type(ty), self.classify_expr(inner, frame));
        merge_status(Some(t), e)
    }

    fn classify_ident(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> ReceiverStatus {
        let Some(sym) = referenced_symbol(self.scoping, id) else {
            return if NON_KAFKA_GLOBALS.contains(&id.name.as_str()) {
                ReceiverStatus::NotKafka
            } else {
                ReceiverStatus::Unanalyzable
            };
        };
        if let Some(&s) = self.value_status.get(&sym) {
            return s;
        }
        match self.imports.get(&sym) {
            Some(ImportedKind::KafkaClient | ImportedKind::KafkaPackageNs) => ReceiverStatus::Kafka,
            Some(
                ImportedKind::HttpReply
                | ImportedKind::NonKafka
                | ImportedKind::Transport
                | ImportedKind::ClientProxyFactory
                | ImportedKind::NestMicroservicesNs,
            ) => ReceiverStatus::NotKafka,
            Some(ImportedKind::UnknownImport | ImportedKind::ClientProxy) | None => {
                ReceiverStatus::Unanalyzable
            }
        }
    }

    fn classify_this_field(&self, frame: Option<Frame>, name: &str) -> ReceiverStatus {
        let Some(frame) = frame else {
            return ReceiverStatus::Unanalyzable;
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
            return ReceiverStatus::Unanalyzable;
        }
        ReceiverStatus::Unanalyzable
    }

    fn classify_call(&self, call: &CallExpression<'_>, frame: Option<Frame>) -> ReceiverStatus {
        if let Some(status) = self.classify_factory_call(call) {
            return status;
        }
        if is_http_reply_chain(call, |root| {
            self.classify_expr(root, frame) == ReceiverStatus::HttpReply
        }) {
            return ReceiverStatus::NotKafka;
        }
        match unwrap_expr(&call.callee) {
            Expression::Identifier(id) => {
                // A local function's own status says nothing about its return value.
                let known_non_kafka = match referenced_symbol(self.scoping, id) {
                    Some(sym) => matches!(self.imports.get(&sym), Some(ImportedKind::NonKafka)),
                    None => NON_KAFKA_GLOBALS.contains(&id.name.as_str()),
                };
                if known_non_kafka {
                    ReceiverStatus::NotKafka
                } else {
                    ReceiverStatus::Unanalyzable
                }
            }
            _ => ReceiverStatus::Unanalyzable,
        }
    }
}
