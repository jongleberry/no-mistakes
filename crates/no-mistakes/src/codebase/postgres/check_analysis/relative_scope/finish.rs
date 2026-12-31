use super::{unproven, CheckFileFacts, FileIdMap};
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use std::sync::Arc;

pub(super) fn finish_projection(files: &mut FileIdMap<CheckFileFacts>) -> u32 {
    let vacant = Arc::default();
    let mut aliases = Vec::new();
    for (_, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        postgres.caller_alias = Default::default();
        compact_profiles(&mut postgres.embedded_sql, &vacant, &mut aliases);
    }
    let count = unproven::count_unproven_member_queries(files.values());
    unproven::note_unproven_member_queries(count);
    count
}

// Detach the other slots for this record before make_mut. Otherwise dropping
// projection inputs would deep-copy calls and helper bodies for each alias.
fn compact_profiles(
    profiles: &mut [(EmbeddedSqlOptions, Arc<EmbeddedSqlFileFacts>)],
    vacant: &Arc<EmbeddedSqlFileFacts>,
    aliases: &mut Vec<usize>,
) {
    for index in 0..profiles.len() {
        let (prior, rest) = profiles.split_at_mut(index);
        let ((_, record), later) = rest.split_first_mut().unwrap();
        if prior.iter().any(|(_, facts)| Arc::ptr_eq(facts, record)) {
            continue;
        }
        for (slot, (_, other)) in later.iter_mut().enumerate() {
            if Arc::ptr_eq(record, other) {
                *other = Arc::clone(vacant);
                aliases.push(slot);
            }
        }
        release_inputs(Arc::make_mut(record), vacant);
        // Different projections can leave identical rule inputs.
        if let Some((_, equal)) = prior.iter().find(|(_, facts)| facts == record) {
            *record = Arc::clone(equal);
        }
        for slot in aliases.drain(..) {
            later[slot].1 = Arc::clone(record);
        }
    }
}

// All importer joins have finished, including the ones that use other
// files' declarations. Rules consume the completed calls and their origins.
fn release_inputs(facts: &mut EmbeddedSqlFileFacts, vacant: &EmbeddedSqlFileFacts) {
    facts.pending_relative.typed.module = Arc::clone(&vacant.pending_relative.typed.module);
    facts.exported_helpers = Default::default();
    facts.exported_programs = Default::default();
    facts.silent_functions = Default::default();
    facts.function_return_fragments = Default::default();
    facts.exported_constants = Default::default();
    facts.exported_const_records = Default::default();
    facts.imported_record_escapes = Vec::new();
    facts.pending_imported = Vec::new();
    facts.lock_helper_summaries = Default::default();
    facts.imported_lock_helpers = Vec::new();
}
