use super::{SqlBoundItem, SqlBoundItemKind};

impl SqlBoundItem {
    pub fn new(
        kind: SqlBoundItemKind,
        alias: Option<String>,
        (line, column): (usize, usize),
    ) -> Self {
        Self {
            kind,
            possible_temporary: None,
            alias,
            alias_explicit: false,
            column_aliases: Vec::new(),
            line,
            column,
            pins: Vec::new(),
            bare_pin_candidates: Vec::new(),
            predicate_conjuncts: Vec::new(),
            pg_catalog_first: false,
            qualified_values: Vec::new(),
            key_schema: None,
            alternative_predicates: Vec::new(),
            nonnull_columns: Vec::new(),
            strict_nonnull_columns: Vec::new(),
            pin_alternatives: 0,
            rejected_alternatives: Vec::new(),
            lateral: false,
            lateral_reads: Vec::new(),
            lateral_qualified_reads: Vec::new(),
            only: false,
            set_operation_arm: false,
        }
    }
}
