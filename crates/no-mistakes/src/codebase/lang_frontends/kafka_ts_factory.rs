use super::kafka_ts_bindings::{KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{referenced_symbol, unwrap_expr};
use super::kafka_ts_imports::ImportedKind;
use super::kafka_ts_topics::spread_cannot_set_keys;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

impl KafkaEnv<'_> {
    pub(super) fn classify_factory_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<ReceiverStatus> {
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
        let mut status = ReceiverStatus::Unanalyzable;
        for prop in &opts.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p)
                    if static_property_key_name(&p.key).as_deref() == Some("transport") =>
                {
                    status = match unwrap_expr(&p.value) {
                        Expression::StaticMemberExpression(m)
                            if self.is_nest_export(
                                &m.object,
                                "Transport",
                                ImportedKind::Transport,
                            ) =>
                        {
                            if m.property.name == "KAFKA" {
                                ReceiverStatus::Kafka
                            } else {
                                ReceiverStatus::NotKafka
                            }
                        }
                        _ => ReceiverStatus::Unanalyzable,
                    };
                }
                ObjectPropertyKind::SpreadProperty(s)
                    if !spread_cannot_set_keys(&s.argument, &["transport"]) =>
                {
                    status = ReceiverStatus::Unanalyzable;
                }
                _ => {}
            }
        }
        Some(status)
    }

    fn is_nest_export(&self, expr: &Expression<'_>, name: &str, kind: ImportedKind) -> bool {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => referenced_symbol(self.scoping, id)
                .is_some_and(|s| self.imports.get(&s) == Some(&kind)),
            Expression::StaticMemberExpression(m) if m.property.name == name => {
                matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id)
                if referenced_symbol(self.scoping, id)
                    .is_some_and(|s| self.imports.get(&s) == Some(&ImportedKind::NestMicroservicesNs)))
            }
            _ => false,
        }
    }
}
