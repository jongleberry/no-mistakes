use super::{unproven, CheckFileFacts, FileIdMap};
use crate::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type RetainedQueries = FxHashMap<Arc<EmbeddedSqlOptions>, FxHashSet<PathBuf>>;

/// Release caller aliases and projection-only embedded SQL inputs once
/// relative and helper projection finish, coalescing equal results and
/// sharing profile options across files.
///
/// Only `postgres-lock-reason`'s `judged_nowhere` reads `inventory_helpers.queries`
/// after projection, and only for `helper.sql_file` when `origin_file` is `None`.
pub(super) fn finish_projection(files: &mut FileIdMap<CheckFileFacts>) -> u32 {
    let keep_queries = collect_retained_queries(files);
    let vacant = Arc::default();
    let mut pending = Vec::new();
    let mut shared_options: Vec<Arc<EmbeddedSqlOptions>> = Vec::new();
    for (path, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        // Keep the first occurrence canonical across batches.
        for (options, _) in &mut postgres.embedded_sql {
            if let Some(shared) = shared_options.iter().find(|prior| *prior == options) {
                *options = Arc::clone(shared);
            } else {
                shared_options.push(Arc::clone(options));
            }
        }
        pending.push((path, postgres));
    }
    super::batches::map(&mut pending, |batch| {
        let mut aliases = Vec::new();
        for (path, postgres) in batch {
            postgres.caller_alias = Default::default();
            compact_profiles(
                path,
                &mut postgres.embedded_sql,
                &vacant,
                &keep_queries,
                &mut aliases,
            );
        }
    });
    let count = unproven::count_unproven_member_queries(files.values());
    unproven::note_unproven_member_queries(count);
    count
}

fn collect_retained_queries(files: &FileIdMap<CheckFileFacts>) -> RetainedQueries {
    let mut keep: RetainedQueries = FxHashMap::default();
    for (_, facts) in files {
        let Some(postgres) = facts.postgres_if_present() else {
            continue;
        };
        for (options, embedded) in &postgres.embedded_sql {
            for helper in &embedded.inventory_helper_calls {
                if helper.origin_file.is_none() {
                    let paths = match keep.get_mut(options) {
                        Some(paths) => paths,
                        None => keep.entry(Arc::clone(options)).or_default(),
                    };
                    paths.insert(helper.sql_file.clone());
                }
            }
        }
    }
    keep
}

// Detach later aliases that share this record and retention policy before
// make_mut, so dropping projection inputs mutates in place instead of copying.
fn compact_profiles(
    path: &Path,
    profiles: &mut [(Arc<EmbeddedSqlOptions>, Arc<EmbeddedSqlFileFacts>)],
    vacant: &Arc<EmbeddedSqlFileFacts>,
    keep_queries: &RetainedQueries,
    aliases: &mut Vec<usize>,
) {
    let keep_flags: Vec<bool> = profiles
        .iter()
        .map(|(options, facts)| {
            !facts.inventory_helpers.queries.is_empty()
                && keep_queries
                    .get(options)
                    .is_some_and(|paths| paths.contains(path))
        })
        .collect();
    let mut processed = vec![false; profiles.len()];
    for index in 0..profiles.len() {
        if processed[index] {
            continue;
        }
        let keep = keep_flags[index];
        let (prior, rest) = profiles.split_at_mut(index);
        let ((_, record), later) = rest.split_first_mut().unwrap();
        for (slot, (_, other)) in later.iter_mut().enumerate() {
            let later_index = index + 1 + slot;
            if !processed[later_index]
                && keep_flags[later_index] == keep
                && Arc::ptr_eq(record, other)
            {
                *other = Arc::clone(vacant);
                aliases.push(slot);
                processed[later_index] = true;
            }
        }
        Arc::make_mut(record).release_projection_state(keep, &vacant.pending_relative.typed.module);
        // Different projections can leave identical rule inputs.
        if let Some((_, equal)) = prior.iter().find(|(_, facts)| facts == record) {
            *record = Arc::clone(equal);
        }
        for slot in aliases.drain(..) {
            later[slot].1 = Arc::clone(record);
        }
    }
}
