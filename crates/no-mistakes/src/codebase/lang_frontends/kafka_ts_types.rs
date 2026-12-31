use super::kafka_ts_bindings::{update_map, KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{referenced_symbol, unwrap_expr, FrameHandler};
use oxc_ast::ast::{Class, Expression, TSTypeAliasDeclaration};
use oxc_ast_visit::{walk, Visit};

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
        let Some(heritage) = &class.heritage else {
            return;
        };
        let sym = class.id.as_ref().and_then(|id| id.symbol_id.get());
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
        if status == ReceiverStatus::Unanalyzable
            || (status == ReceiverStatus::NotKafka
                && !self.env.is_known_non_kafka_ctor(&heritage.expression))
        {
            self.changed |= self.env.class_has_external_base.insert(class_idx);
        }
        if let Some(sym) = sym {
            if status != ReceiverStatus::NotKafka {
                self.changed |= update_map(&mut self.env.class_ctor_status, sym, status);
                self.changed |= update_map(&mut self.env.type_status, sym, status);
            }
        }
    }
}

impl<'a> Visit<'a> for TypePass<'_, 'a> {
    fn visit_ts_type_alias_declaration(&mut self, decl: &TSTypeAliasDeclaration<'a>) {
        if let Some(sym) = decl.id.symbol_id.get() {
            let status = self.env.classify_type(&decl.type_annotation);
            if status != ReceiverStatus::NotKafka {
                self.changed |= update_map(&mut self.env.type_status, sym, status);
            }
        }
        walk::walk_ts_type_alias_declaration(self, decl);
    }
}
