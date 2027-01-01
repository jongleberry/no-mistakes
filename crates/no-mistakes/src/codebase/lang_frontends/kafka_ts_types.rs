use super::kafka_ts_bindings::{update_map, KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{referenced_symbol, unwrap_expr, FrameHandler};
use super::kafka_ts_imports::{is_nest_kafka_client_name, ImportedKind};
use super::kafka_ts_packages::NON_KAFKA_GLOBAL_TYPES;
use oxc_ast::ast::{Class, Expression, IdentifierReference, TSTypeAliasDeclaration};
use oxc_ast_visit::{walk, Visit};

impl KafkaEnv<'_> {
    pub(super) fn classify_ctor(&self, expr: &Expression<'_>) -> ReceiverStatus {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => {
                let Some(sym) = referenced_symbol(self.scoping, id) else {
                    return if NON_KAFKA_GLOBAL_TYPES.contains(&id.name.as_str()) {
                        ReceiverStatus::NotKafka
                    } else {
                        ReceiverStatus::Unanalyzable
                    };
                };
                if let Some(&s) = self.class_ctor_status.get(&sym) {
                    return s;
                }
                match self.imports.get(&sym) {
                    Some(ImportedKind::KafkaClient) => ReceiverStatus::Kafka,
                    Some(ImportedKind::NonKafka) => ReceiverStatus::NotKafka,
                    _ => ReceiverStatus::Unanalyzable,
                }
            }
            Expression::StaticMemberExpression(m) => match unwrap_expr(&m.object) {
                Expression::Identifier(obj) => {
                    self.classify_ns_member(obj, m.property.name.as_str())
                }
                _ => ReceiverStatus::Unanalyzable,
            },
            _ => ReceiverStatus::Unanalyzable,
        }
    }

    pub(super) fn classify_ns_member(
        &self,
        obj: &IdentifierReference<'_>,
        member: &str,
    ) -> ReceiverStatus {
        let Some(sym) = referenced_symbol(self.scoping, obj) else {
            return ReceiverStatus::Unanalyzable;
        };
        match self.imports.get(&sym) {
            Some(ImportedKind::NestMicroservicesNs) if is_nest_kafka_client_name(member) => {
                ReceiverStatus::Kafka
            }
            Some(ImportedKind::NestMicroservicesNs) if member == "ClientProxy" => {
                ReceiverStatus::Unanalyzable
            }
            Some(ImportedKind::NestMicroservicesNs | ImportedKind::NonKafka) => {
                ReceiverStatus::NotKafka
            }
            Some(ImportedKind::KafkaPackageNs) => ReceiverStatus::Kafka,
            _ => ReceiverStatus::Unanalyzable,
        }
    }
}

pub(super) struct ClassPass<'e, 'a> {
    pub(super) env: &'e mut KafkaEnv<'a>,
}

impl<'a> FrameHandler<'a> for ClassPass<'_, 'a> {
    fn on_class(&mut self, class_idx: usize, class: &Class<'a>) {
        if let Some(sym) = class.id.as_ref().and_then(|id| id.symbol_id.get()) {
            self.env.class_symbols.insert(sym, class_idx);
        }
    }
}

pub(super) struct TypePass<'e, 'a> {
    pub(super) env: &'e mut KafkaEnv<'a>,
    pub(super) changed: bool,
}

impl<'a> FrameHandler<'a> for TypePass<'_, 'a> {
    fn on_class(&mut self, class_idx: usize, class: &Class<'a>) {
        let sym = class.id.as_ref().and_then(|id| id.symbol_id.get());
        let Some(heritage) = &class.heritage else {
            if let Some(sym) = sym {
                self.changed |= update_map(
                    &mut self.env.class_ctor_status,
                    sym,
                    ReceiverStatus::NotKafka,
                );
                self.changed |=
                    update_map(&mut self.env.type_status, sym, ReceiverStatus::NotKafka);
            }
            return;
        };
        if let Expression::Identifier(id) = unwrap_expr(&heritage.expression) {
            if let Some(parent_sym) = referenced_symbol(self.env.scoping, id) {
                if let Some(&parent_idx) = self.env.class_symbols.get(&parent_sym) {
                    if self.env.class_parent.insert(class_idx, parent_idx) != Some(parent_idx) {
                        self.changed = true;
                    }
                    if let (Some(sym), Some(&s)) =
                        (sym, self.env.class_ctor_status.get(&parent_sym))
                    {
                        self.changed |= update_map(&mut self.env.class_ctor_status, sym, s);
                        self.changed |= update_map(&mut self.env.type_status, sym, s);
                    }
                    return;
                }
            }
        }
        let status = self.env.classify_ctor(&heritage.expression);
        if status == ReceiverStatus::Unanalyzable {
            self.changed |= self.env.class_has_external_base.insert(class_idx);
        }
        if let Some(sym) = sym {
            self.changed |= update_map(&mut self.env.class_ctor_status, sym, status);
            self.changed |= update_map(&mut self.env.type_status, sym, status);
        }
    }
}

impl<'a> Visit<'a> for TypePass<'_, 'a> {
    fn visit_ts_type_alias_declaration(&mut self, decl: &TSTypeAliasDeclaration<'a>) {
        if let Some(sym) = decl.id.symbol_id.get() {
            let status = self.env.classify_type(&decl.type_annotation);
            self.changed |= update_map(&mut self.env.type_status, sym, status);
        }
        walk::walk_ts_type_alias_declaration(self, decl);
    }
}
