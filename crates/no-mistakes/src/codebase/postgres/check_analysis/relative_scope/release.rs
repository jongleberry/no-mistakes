//! Release projection-only embedded SQL state once relative projection finishes.
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use crate::codebase::ts_source::FileIdMap;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;
use std::sync::Arc;

struct Group {
    ptr: *const EmbeddedSqlFileFacts,
    arc: Arc<EmbeddedSqlFileFacts>,
    needs_keep: bool,
    needs_drop: bool,
    kept: Option<Arc<EmbeddedSqlFileFacts>>,
    dropped: Option<Arc<EmbeddedSqlFileFacts>>,
}

/// Drop projection-only fields from every embedded SQL profile in place and
/// re-share profiles that become equal afterward.
///
/// Only `postgres-lock-reason`'s `judged_nowhere` reads `inventory_helpers.queries`
/// after projection, and only for `helper.sql_file` when `origin_file` is `None`.
pub(super) fn release_projection_facts(files: &mut FileIdMap<CheckFileFacts>) {
    let keep_queries = collect_retained_queries(files);
    for (path, facts) in &mut *files {
        let Some(postgres) = facts.postgres_if_present_mut() else {
            continue;
        };
        if postgres.embedded_sql.is_empty() {
            continue;
        }
        let entries = std::mem::take(&mut postgres.embedded_sql);
        let mut groups: Vec<Group> = Vec::with_capacity(entries.len());
        let mut slots: Vec<(EmbeddedSqlOptions, usize, bool)> = Vec::with_capacity(entries.len());
        for (options, arc) in entries {
            let keep = !arc.inventory_helpers.queries.is_empty()
                && keep_queries
                    .get(&options)
                    .is_some_and(|paths| paths.contains(path.as_path()));
            let ptr = Arc::as_ptr(&arc);
            let index = match groups.iter().position(|group| group.ptr == ptr) {
                Some(index) => index,
                None => {
                    let index = groups.len();
                    groups.push(Group {
                        ptr,
                        arc,
                        needs_keep: false,
                        needs_drop: false,
                        kept: None,
                        dropped: None,
                    });
                    index
                }
            };
            if keep {
                groups[index].needs_keep = true;
            } else {
                groups[index].needs_drop = true;
            }
            slots.push((options, index, keep));
        }

        if groups.len() == 1 && !(groups[0].needs_keep && groups[0].needs_drop) {
            let group = &mut groups[0];
            release_arc(&mut group.arc, group.needs_keep);
            postgres.embedded_sql = slots
                .into_iter()
                .map(|(options, _, _)| (options, Arc::clone(&group.arc)))
                .collect();
            continue;
        }

        let mut unique: Vec<Arc<EmbeddedSqlFileFacts>> = Vec::with_capacity(groups.len());
        for group in &mut groups {
            if group.needs_keep && group.needs_drop {
                release_arc(&mut group.arc, true);
                let mut dropped = Arc::new((*group.arc).clone());
                if !dropped.inventory_helpers.queries.is_empty() {
                    Arc::make_mut(&mut dropped).inventory_helpers.queries = Default::default();
                }
                group.kept = Some(dedup_arc(&mut unique, Arc::clone(&group.arc)));
                group.dropped = Some(dedup_arc(&mut unique, dropped));
            } else {
                let keep = group.needs_keep;
                release_arc(&mut group.arc, keep);
                let shared = dedup_arc(&mut unique, Arc::clone(&group.arc));
                if keep {
                    group.kept = Some(shared);
                } else {
                    group.dropped = Some(shared);
                }
            }
        }

        postgres.embedded_sql = slots
            .into_iter()
            .map(|(options, index, keep)| {
                let slot = if keep {
                    &groups[index].kept
                } else {
                    &groups[index].dropped
                };
                (options, Arc::clone(slot.as_ref().expect("cleaned profile")))
            })
            .collect();
    }
}

fn release_arc(arc: &mut Arc<EmbeddedSqlFileFacts>, keep: bool) {
    if let Some(inner) = Arc::get_mut(arc) {
        inner.release_projection_state(keep);
        return;
    }
    if arc.has_projection_state(keep) {
        Arc::make_mut(arc).release_projection_state(keep);
    }
}

fn collect_retained_queries(
    files: &FileIdMap<CheckFileFacts>,
) -> FxHashMap<EmbeddedSqlOptions, FxHashSet<PathBuf>> {
    let mut keep: FxHashMap<EmbeddedSqlOptions, FxHashSet<PathBuf>> = FxHashMap::default();
    for (_, facts) in files {
        let Some(postgres) = facts.postgres_if_present() else {
            continue;
        };
        for (options, embedded) in &postgres.embedded_sql {
            for helper in &embedded.inventory_helper_calls {
                if helper.origin_file.is_none() {
                    let paths = match keep.get_mut(options) {
                        Some(paths) => paths,
                        None => keep.entry(options.clone()).or_default(),
                    };
                    paths.insert(helper.sql_file.clone());
                }
            }
        }
    }
    keep
}

fn dedup_arc(
    unique: &mut Vec<Arc<EmbeddedSqlFileFacts>>,
    candidate: Arc<EmbeddedSqlFileFacts>,
) -> Arc<EmbeddedSqlFileFacts> {
    if let Some(existing) = unique.iter().find(|existing| ***existing == *candidate) {
        return Arc::clone(existing);
    }
    unique.push(Arc::clone(&candidate));
    candidate
}
