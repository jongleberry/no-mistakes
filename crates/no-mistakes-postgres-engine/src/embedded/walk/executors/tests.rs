use super::super::super::EmbeddedSqlKind;
use super::super::BindingState;

// Keep the exact pre-proof field list: a scalar proof must not silently grow
// every SQL binding or add a heap allocation.
struct LegacyBindingState {
    builder_identity: Option<u32>,
    builder_effect_revision: u64,
    condition_key: Option<(u64, u32)>,
    variants: Option<Vec<super::super::variants::Recovered>>,
    sql: Option<String>,
    kind: EmbeddedSqlKind,
    line: u32,
    initialized: bool,
    sql_builder: bool,
    sql_source_positions: Vec<super::super::super::super::EmbeddedSqlSourcePosition>,
}

impl LegacyBindingState {
    fn field_bytes(&self) -> usize {
        std::mem::size_of_val(&self.builder_identity)
            + std::mem::size_of_val(&self.builder_effect_revision)
            + std::mem::size_of_val(&self.condition_key)
            + std::mem::size_of_val(&self.variants)
            + std::mem::size_of_val(&self.sql)
            + std::mem::size_of_val(&self.kind)
            + std::mem::size_of_val(&self.line)
            + std::mem::size_of_val(&self.initialized)
            + std::mem::size_of_val(&self.sql_builder)
            + std::mem::size_of_val(&self.sql_source_positions)
    }
}

#[test]
fn executor_alias_proof_preserves_binding_layout() {
    let legacy = LegacyBindingState {
        builder_identity: None,
        builder_effect_revision: 0,
        condition_key: None,
        variants: None,
        sql: None,
        kind: EmbeddedSqlKind::Inline,
        line: 0,
        initialized: false,
        sql_builder: false,
        sql_source_positions: Vec::new(),
    };
    let old = std::mem::size_of_val(&legacy);
    let new = std::mem::size_of::<BindingState>();
    let field_bytes = legacy.field_bytes();
    eprintln!("BindingState legacy={old} candidate={new} legacy_fields={field_bytes}");
    assert_eq!(new, old);
}
