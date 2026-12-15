use no_mistakes_postgres_sql::SchemaProvenance;

/// Track the earliest eligible migration location independently of table order.
#[derive(Default)]
pub struct Deferred(pub Option<SchemaProvenance>);

impl Deferred {
    pub(crate) fn record(&mut self, origin: &SchemaProvenance) {
        if self.0.as_ref().is_none_or(|first| origin < first) {
            self.0 = Some(origin.clone());
        }
    }
}
