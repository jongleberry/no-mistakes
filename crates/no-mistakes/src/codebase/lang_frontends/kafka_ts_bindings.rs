use super::kafka_ts_frames::{referenced_symbol, unwrap_expr};
use super::kafka_ts_imports::{is_nest_kafka_client_name, ImportedKind};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, TSType, TSTypeName};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReceiverStatus {
    Kafka,
    NotKafka,
    Unanalyzable,
}

pub(super) fn merge_status(
    current: Option<ReceiverStatus>,
    next: ReceiverStatus,
) -> ReceiverStatus {
    match (current, next) {
        (Some(ReceiverStatus::Kafka), _) | (_, ReceiverStatus::Kafka) => ReceiverStatus::Kafka,
        (Some(ReceiverStatus::Unanalyzable), _) | (_, ReceiverStatus::Unanalyzable) => {
            ReceiverStatus::Unanalyzable
        }
        _ => ReceiverStatus::NotKafka,
    }
}

pub(super) fn update_map(
    map: &mut FxHashMap<SymbolId, ReceiverStatus>,
    sym: SymbolId,
    next: ReceiverStatus,
) -> bool {
    let merged = merge_status(map.get(&sym).copied(), next);
    if map.get(&sym).copied() == Some(merged) {
        return false;
    }
    map.insert(sym, merged);
    true
}

pub(super) struct KafkaEnv<'a> {
    pub(super) scoping: &'a Scoping,
    pub(super) imports: FxHashMap<SymbolId, ImportedKind>,
    pub(super) class_symbols: FxHashMap<SymbolId, usize>,
    pub(super) class_parent: FxHashMap<usize, usize>,
    pub(super) class_has_external_base: FxHashSet<usize>,
    pub(super) type_status: FxHashMap<SymbolId, ReceiverStatus>,
    pub(super) class_ctor_status: FxHashMap<SymbolId, ReceiverStatus>,
    pub(super) value_status: FxHashMap<SymbolId, ReceiverStatus>,
    pub(super) field_status: FxHashMap<(usize, bool, String), ReceiverStatus>,
}

impl<'a> KafkaEnv<'a> {
    pub(super) fn new(scoping: &'a Scoping, imports: FxHashMap<SymbolId, ImportedKind>) -> Self {
        Self {
            scoping,
            imports,
            class_symbols: FxHashMap::default(),
            class_parent: FxHashMap::default(),
            class_has_external_base: FxHashSet::default(),
            type_status: FxHashMap::default(),
            class_ctor_status: FxHashMap::default(),
            value_status: FxHashMap::default(),
            field_status: FxHashMap::default(),
        }
    }

    pub(super) fn classify_type(&self, ty: &TSType<'_>) -> ReceiverStatus {
        match ty {
            TSType::TSTypeReference(r) => self.classify_type_name(&r.type_name),
            TSType::TSUnionType(union) => {
                let mut members = union.types.iter().filter(|m| {
                    !matches!(m, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_))
                });
                let Some(first) = members.next() else {
                    return ReceiverStatus::NotKafka;
                };
                let mut saw_kafka = false;
                let mut saw_other = false;
                for m in std::iter::once(first).chain(members) {
                    match self.classify_type(m) {
                        ReceiverStatus::Kafka => saw_kafka = true,
                        ReceiverStatus::Unanalyzable => return ReceiverStatus::Unanalyzable,
                        ReceiverStatus::NotKafka => saw_other = true,
                    }
                }
                match (saw_kafka, saw_other) {
                    (true, false) => ReceiverStatus::Kafka,
                    (true, true) => ReceiverStatus::Unanalyzable,
                    _ => ReceiverStatus::NotKafka,
                }
            }
            TSType::TSIntersectionType(i) => {
                i.types.iter().fold(ReceiverStatus::NotKafka, |acc, m| {
                    merge_status(Some(acc), self.classify_type(m))
                })
            }
            TSType::TSParenthesizedType(inner) => self.classify_type(&inner.type_annotation),
            _ => ReceiverStatus::NotKafka,
        }
    }

    fn classify_type_name(&self, name: &TSTypeName<'_>) -> ReceiverStatus {
        match name {
            TSTypeName::IdentifierReference(id) => {
                let Some(sym) = referenced_symbol(self.scoping, id) else {
                    return ReceiverStatus::NotKafka;
                };
                if let Some(&s) = self
                    .type_status
                    .get(&sym)
                    .or_else(|| self.class_ctor_status.get(&sym))
                {
                    return s;
                }
                match self.imports.get(&sym) {
                    Some(ImportedKind::KafkaClient | ImportedKind::KafkaPackageNs) => {
                        ReceiverStatus::Kafka
                    }
                    Some(ImportedKind::ClientProxy | ImportedKind::UnknownImport) => {
                        ReceiverStatus::Unanalyzable
                    }
                    _ => ReceiverStatus::NotKafka,
                }
            }
            TSTypeName::QualifiedName(q) => {
                let TSTypeName::IdentifierReference(left) = &q.left else {
                    return ReceiverStatus::NotKafka;
                };
                self.classify_ns_member(left, q.right.name.as_str())
            }
            TSTypeName::ThisExpression(_) => ReceiverStatus::NotKafka,
        }
    }

    pub(super) fn classify_ctor(&self, expr: &Expression<'_>) -> ReceiverStatus {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => {
                let Some(sym) = referenced_symbol(self.scoping, id) else {
                    return ReceiverStatus::NotKafka;
                };
                if let Some(&s) = self.class_ctor_status.get(&sym) {
                    return s;
                }
                match self.imports.get(&sym) {
                    Some(ImportedKind::KafkaClient) => ReceiverStatus::Kafka,
                    Some(ImportedKind::UnknownImport) => ReceiverStatus::Unanalyzable,
                    _ => ReceiverStatus::NotKafka,
                }
            }
            Expression::StaticMemberExpression(m) => match unwrap_expr(&m.object) {
                Expression::Identifier(obj) => {
                    self.classify_ns_member(obj, m.property.name.as_str())
                }
                _ => ReceiverStatus::NotKafka,
            },
            _ => ReceiverStatus::NotKafka,
        }
    }

    pub(super) fn is_known_non_kafka_ctor(&self, expr: &Expression<'_>) -> bool {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => referenced_symbol(self.scoping, id)
                .is_some_and(|sym| self.imports.get(&sym) == Some(&ImportedKind::NonKafka)),
            Expression::StaticMemberExpression(m) => {
                matches!(unwrap_expr(&m.object), Expression::Identifier(obj)
                if referenced_symbol(self.scoping, obj).is_some_and(|sym| self.imports.get(&sym) == Some(&ImportedKind::NonKafka)))
            }
            _ => false,
        }
    }

    fn classify_ns_member(
        &self,
        obj: &oxc_ast::ast::IdentifierReference<'_>,
        member: &str,
    ) -> ReceiverStatus {
        let Some(sym) = referenced_symbol(self.scoping, obj) else {
            return ReceiverStatus::NotKafka;
        };
        match self.imports.get(&sym) {
            Some(ImportedKind::NestMicroservicesNs) if is_nest_kafka_client_name(member) => {
                ReceiverStatus::Kafka
            }
            Some(ImportedKind::NestMicroservicesNs) if member == "ClientProxy" => {
                ReceiverStatus::Unanalyzable
            }
            Some(ImportedKind::KafkaPackageNs) => ReceiverStatus::Kafka,
            Some(ImportedKind::UnknownImport) => ReceiverStatus::Unanalyzable,
            _ => ReceiverStatus::NotKafka,
        }
    }
}
