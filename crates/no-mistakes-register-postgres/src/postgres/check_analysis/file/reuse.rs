mod key;
mod names;
mod walk;

use crate::postgres::embedded::{
    prepare_explain_write_rollback, scoped_bindings, SharedWalkInputs, WalkReuseSignals,
};
use crate::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use key::{
    derive_non_tx, has_explain_calls, has_object_queries, imported_names, is_tx_inert, store_rep,
    PreWalkKey,
};
use no_mistakes_core::codebase::postgres_analysis::FileInput;
use std::collections::BTreeMap;
use walk::{walk_profile, WalkCtx};

struct GroupRep {
    indices: Vec<usize>,
    head_calls_only: bool,
}

fn group_profiles(
    profiles: &[EmbeddedSqlOptions],
    source: &str,
    input: FileInput<'_, '_>,
) -> BTreeMap<PreWalkKey, Vec<GroupRep>> {
    let names = imported_names(input.program);
    let present = names::ProfileNames::new(profiles, source, input.program);
    let mut key_to_group: BTreeMap<PreWalkKey, (PreWalkKey, usize)> = BTreeMap::new();
    let mut families: BTreeMap<PreWalkKey, Vec<GroupRep>> = BTreeMap::new();
    for (index, options) in profiles.iter().enumerate() {
        let head_calls_only = input.plan.embedded_sql_head_calls_only.contains(options);
        let key = PreWalkKey::new(
            options,
            head_calls_only,
            &names,
            &present,
            input.plan.postgres_grouping,
        );
        if let Some((family, pos)) = key_to_group.get(&key) {
            families
                .get_mut(family)
                .expect("family")
                .get_mut(*pos)
                .expect("rep")
                .indices
                .push(index);
            continue;
        }
        let family = key.base_family();
        let reps = families.entry(family.clone()).or_default();
        let pos = reps.len();
        reps.push(GroupRep {
            indices: vec![index],
            head_calls_only,
        });
        key_to_group.insert(key, (family, pos));
    }
    families
}

pub(super) fn collect_multiple(
    profiles: &[EmbeddedSqlOptions],
    file_queries: Option<&super::file_queries::FileQueries>,
    input: FileInput<'_, '_>,
    scopes: &mut scoped_bindings::PreparedScopes,
) -> Vec<(EmbeddedSqlOptions, EmbeddedSqlFileFacts)> {
    let families = group_profiles(profiles, input.source, input);
    let mut ctx = WalkCtx {
        file_queries,
        input,
        shared: SharedWalkInputs::default(),
        functions_cache: BTreeMap::new(),
    };
    let mut results: Vec<Option<EmbeddedSqlFileFacts>> = vec![None; profiles.len()];
    for reps in families.into_values() {
        let (mut phase1, mut phase2, mut phase3) = (Vec::new(), Vec::new(), Vec::new());
        for rep in reps {
            let options = &profiles[rep.indices[0]];
            if options.track_explain_write_rollback {
                phase3.push(rep);
            } else if options.track_transaction_helpers {
                phase1.push(rep);
            } else {
                phase2.push(rep);
            }
        }
        let mut checked_first_tx = false;
        let mut first_tx: Option<(usize, bool)> = None;
        let need_tx_snapshot = phase1.len() > 1 || !phase2.is_empty();
        // Deferred imports carry the originating profile's lock flags. Only
        // derive the ordinary projection, never another lock profile.
        let allow_named = phase1.len() == 1
            && phase2.iter().all(|rep| {
                let options = &profiles[rep.indices[0]];
                !options.track_share_lock_writes
                    && !options.track_redundant_prelocks
                    && !options.preserve_sql_receiver_identity
            });
        for rep in phase1 {
            let options = &profiles[rep.indices[0]];
            if let Some((index, _)) = first_tx {
                let facts = results[index].clone().expect("stored transaction facts");
                store_rep(&mut results, &rep.indices, facts);
                continue;
            }
            let signals = WalkReuseSignals::default();
            let (facts, no_tx) =
                walk_profile(&mut ctx, scopes, options, rep.head_calls_only, &signals);
            if !checked_first_tx {
                checked_first_tx = true;
                if need_tx_snapshot
                    && is_tx_inert(&facts, &signals, no_tx)
                    && (facts.pending_relative.typed.named_calls.is_empty()
                        || (allow_named && key::can_project_named(&facts, options)))
                {
                    first_tx = Some((rep.indices[0], signals.saw_member_query_text.get()));
                }
            }
            store_rep(&mut results, &rep.indices, facts);
        }
        let need_phase2_base = !phase3.is_empty();
        let mut phase2_base: Option<(EmbeddedSqlFileFacts, bool)> = None;
        for rep in phase2 {
            let options = &profiles[rep.indices[0]];
            let (facts, saw_member_text) = if let Some((index, saw_member_text)) = first_tx {
                let tx_facts = results[index].as_ref().expect("stored transaction facts");
                (derive_non_tx(tx_facts), saw_member_text)
            } else {
                let signals = WalkReuseSignals::default();
                let (facts, _) =
                    walk_profile(&mut ctx, scopes, options, rep.head_calls_only, &signals);
                (facts, signals.saw_member_query_text.get())
            };
            if need_phase2_base && phase2_base.is_none() {
                phase2_base = Some((facts.clone(), saw_member_text));
            }
            store_rep(&mut results, &rep.indices, facts);
        }
        for rep in phase3 {
            let options = &profiles[rep.indices[0]];
            let reuse = !options.track_transaction_helpers
                && phase2_base
                    .as_ref()
                    .is_some_and(|(base, saw)| !*saw && !has_object_queries(base));
            let facts = if reuse {
                let mut derived = phase2_base.as_ref().expect("base").0.clone();
                if !rep.head_calls_only && has_explain_calls(&derived) {
                    prepare_explain_write_rollback(ctx.input.program, &mut derived, options);
                }
                derived
            } else {
                walk_profile(
                    &mut ctx,
                    scopes,
                    options,
                    rep.head_calls_only,
                    &WalkReuseSignals::default(),
                )
                .0
            };
            store_rep(&mut results, &rep.indices, facts);
        }
    }
    profiles
        .iter()
        .cloned()
        .zip(results.into_iter().map(|facts| facts.expect("result")))
        .collect()
}
