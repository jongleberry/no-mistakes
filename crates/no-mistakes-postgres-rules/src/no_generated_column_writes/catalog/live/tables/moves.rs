use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};
use no_mistakes_postgres_sql::idents::relation_part_key;

impl LiveTables<'_> {
    pub(in super::super) fn unresolved_move(
        &mut self,
        key: &str,
        schema: &str,
        scope: Option<&SqlCreationNamespace>,
    ) {
        let bare = relation_suffix_key(key);
        let destination = format!("{}.{bare}", relation_part_key(schema));
        if self.relations.contains_key(&destination) {
            return;
        }
        // A guarded move may match a CREATE whose placement is still unknown.
        // Its old identity and its destination can both shadow later peers.
        if let Some(table) = self.relations.get(bare) {
            if let Some(path) = table.identity.ordered_path() {
                if path
                    .iter()
                    .any(|part| key == format!("{}.{bare}", relation_part_key(part)))
                {
                    let mut candidate = table.clone();
                    candidate.identity = candidate.identity.without_qualification();
                    candidate.possibly_dropped = true;
                    self.relations.insert(destination, candidate);
                    return;
                }
            }
        }
        self.unresolved_drop(key, scope);
    }
}
