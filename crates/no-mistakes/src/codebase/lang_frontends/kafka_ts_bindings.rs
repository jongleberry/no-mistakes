use super::kafka_ts_frames::referenced_symbol;
use super::kafka_ts_imports::ImportedKind;
use super::kafka_ts_packages::NON_KAFKA_GLOBAL_TYPES;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{TSType, TSTypeName};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReceiverStatus {
    Kafka,
    HttpReply,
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
        (None | Some(ReceiverStatus::HttpReply), ReceiverStatus::HttpReply) => {
            ReceiverStatus::HttpReply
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
            TSType::TSUnionType(union) => self.classify_union(union),
            TSType::TSIntersectionType(i) => {
                i.types.iter().fold(ReceiverStatus::NotKafka, |acc, m| {
                    merge_status(Some(acc), self.classify_type(m))
                })
            }
            TSType::TSParenthesizedType(inner) => self.classify_type(&inner.type_annotation),
            TSType::TSAnyKeyword(_)
            | TSType::TSUnknownKeyword(_)
            | TSType::TSObjectKeyword(_)
            | TSType::TSTypeLiteral(_) => ReceiverStatus::Unanalyzable,
            TSType::TSStringKeyword(_)
            | TSType::TSNumberKeyword(_)
            | TSType::TSBooleanKeyword(_)
            | TSType::TSBigIntKeyword(_)
            | TSType::TSSymbolKeyword(_)
            | TSType::TSVoidKeyword(_)
            | TSType::TSUndefinedKeyword(_)
            | TSType::TSNullKeyword(_)
            | TSType::TSNeverKeyword(_)
            | TSType::TSLiteralType(_)
            | TSType::TSArrayType(_)
            | TSType::TSTupleType(_)
            | TSType::TSFunctionType(_)
            | TSType::TSConstructorType(_) => ReceiverStatus::NotKafka,
            _ => ReceiverStatus::Unanalyzable,
        }
    }

    fn classify_union(&self, union: &oxc_ast::ast::TSUnionType<'_>) -> ReceiverStatus {
        let mut members = union
            .types
            .iter()
            .filter(|m| !matches!(m, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)));
        let Some(first) = members.next() else {
            return ReceiverStatus::NotKafka;
        };
        let (mut saw_kafka, mut saw_not) = (false, false);
        for m in std::iter::once(first).chain(members) {
            match self.classify_type(m) {
                ReceiverStatus::Kafka => saw_kafka = true,
                ReceiverStatus::Unanalyzable => return ReceiverStatus::Unanalyzable,
                ReceiverStatus::HttpReply | ReceiverStatus::NotKafka => saw_not = true,
            }
        }
        match (saw_kafka, saw_not) {
            (true, false) => ReceiverStatus::Kafka,
            (false, true) => ReceiverStatus::NotKafka,
            _ => ReceiverStatus::Unanalyzable,
        }
    }

    fn classify_type_name(&self, name: &TSTypeName<'_>) -> ReceiverStatus {
        match name {
            TSTypeName::IdentifierReference(id) => {
                let Some(sym) = referenced_symbol(self.scoping, id) else {
                    return if NON_KAFKA_GLOBAL_TYPES.contains(&id.name.as_str()) {
                        ReceiverStatus::NotKafka
                    } else {
                        ReceiverStatus::Unanalyzable
                    };
                };
                if let Some(&s) = self
                    .type_status
                    .get(&sym)
                    .or_else(|| self.class_ctor_status.get(&sym))
                {
                    return s;
                }
                match self.imports.get(&sym) {
                    Some(ImportedKind::HttpReply) => ReceiverStatus::HttpReply,
                    Some(ImportedKind::KafkaClient | ImportedKind::KafkaPackageNs) => {
                        ReceiverStatus::Kafka
                    }
                    Some(
                        ImportedKind::NonKafka
                        | ImportedKind::Transport
                        | ImportedKind::ClientProxyFactory
                        | ImportedKind::NestMicroservicesNs,
                    ) => ReceiverStatus::NotKafka,
                    Some(ImportedKind::ClientProxy | ImportedKind::UnknownImport) | None => {
                        ReceiverStatus::Unanalyzable
                    }
                }
            }
            TSTypeName::QualifiedName(q) => {
                let TSTypeName::IdentifierReference(left) = &q.left else {
                    return ReceiverStatus::Unanalyzable;
                };
                self.classify_ns_member(left, q.right.name.as_str())
            }
            TSTypeName::ThisExpression(_) => ReceiverStatus::Unanalyzable,
        }
    }
}
