//! Shares Phase 1 evaluation of base modules imported by multiple specs.

use super::values::{TestCall, Value};
use super::{finish_spec, Evaluator, NavigationModules, Navigations};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "snapshot_specifiers.rs"]
mod snapshot_specifiers;
use snapshot_specifiers::{collect_spec_imports, select_base_candidates};

/// Maximum number of shared base modules snapshotted for each frontend app.
const MAX_SHARED_BASES: usize = 16;
/// Keep snapshots well below `instances::LIMIT` (256).
const MAX_SNAPSHOT_INSTANCES: usize = 64;

struct BaseEntry {
    plain: Arc<OwnedEvaluator>,
    with_auto: Option<Arc<OwnedEvaluator>>,
}

/// Phase 1 evaluator snapshots for shared base modules.
pub struct BaseSnapshots {
    bases: FxHashMap<PathBuf, BaseEntry>,
    spec_base: FxHashMap<PathBuf, (PathBuf, bool)>,
}

/// Lifetime-erased evaluator state produced by Phase 1 `settle()`.
struct OwnedEvaluator {
    files: Vec<super::File>,
    file_ids: FxHashMap<PathBuf, Option<super::FileId>>,
    instances: super::instances::Instances,
    texts: Vec<String>,
    text_ids: FxHashMap<String, super::TextId>,
    cells: FxHashMap<super::Cell, super::Values>,
    fields: FxHashMap<super::Receiver, Vec<super::TextId>>,
    results: Vec<super::Entry>,
    memo: FxHashMap<super::Memo, u32>,
    reached: Vec<super::ReachedFunction>,
    reached_set: FxHashSet<super::Site>,
    changes: Vec<super::Dependencies>,
    changed_since: Vec<super::Dependencies>,
    navigations: FxHashMap<super::Site, (super::Values, bool)>,
    has_base_override: bool,
    unparsed: std::collections::BTreeSet<PathBuf>,
}

impl OwnedEvaluator {
    fn from_evaluator(e: Evaluator<'_>) -> Self {
        Self {
            files: e.files,
            file_ids: e.file_ids,
            instances: e.instances,
            texts: e.texts,
            text_ids: e.text_ids,
            cells: e.cells,
            fields: e.fields,
            results: e.results,
            memo: e.memo,
            reached: e.reached,
            reached_set: e.reached_set,
            changes: e.changes,
            changed_since: e.changed_since,
            navigations: e.navigations,
            has_base_override: e.has_base_override,
            unparsed: e.unparsed,
        }
    }

    fn to_evaluator<'m>(&self, modules: &'m dyn NavigationModules) -> Evaluator<'m> {
        Evaluator {
            modules,
            files: self.files.clone(),
            file_ids: self.file_ids.clone(),
            instances: self.instances.clone(),
            texts: self.texts.clone(),
            text_ids: self.text_ids.clone(),
            cells: self.cells.clone(),
            fields: self.fields.clone(),
            results: self.results.clone(),
            memo: self.memo.clone(),
            reached: self.reached.clone(),
            reached_set: self.reached_set.clone(),
            escaped: fx_set(),
            changes: self.changes.clone(),
            changed_since: self.changed_since.clone(),
            read: 0,
            use_types: false,
            assume_unknown: false,
            navigations: self.navigations.clone(),
            has_base_override: self.has_base_override,
            unparsed: self.unparsed.clone(),
        }
    }
}

/// Snapshot Phase 1 state for base modules imported unconditionally by `>= 2` specs.
pub fn prepare_shared_bases(
    specs: &[&Path],
    modules: &(dyn NavigationModules + Sync),
) -> BaseSnapshots {
    use rayon::prelude::*;
    let spec_imports = collect_spec_imports(specs, modules);
    let candidates = select_base_candidates(&spec_imports, MAX_SHARED_BASES);

    let built: Vec<_> = candidates
        .into_par_iter()
        .enumerate()
        .filter_map(|(rank, (path, count))| {
            let entry = build_base_entry(&path, modules)?;
            Some((rank, path, count, entry))
        })
        .collect();
    let (mut bases, mut order) = (fx_map(), fx_map());
    for (rank, path, count, entry) in built {
        order.insert(path.clone(), (count, rank));
        bases.insert(path, entry);
    }
    let mut spec_base = fx_map();
    for (spec, targets) in spec_imports {
        let best = targets
            .into_iter()
            .filter_map(|(target, run_auto)| {
                let &(count, rank) = order.get(&target)?;
                let entry = bases.get(&target)?;
                (!entry.plain.file_ids.contains_key(spec))
                    .then_some((count, rank, target, run_auto))
            })
            .min_by(|l, r| r.0.cmp(&l.0).then_with(|| l.1.cmp(&r.1)));
        if let Some((_, _, target, run_auto)) = best {
            let use_auto = run_auto
                && bases[&target]
                    .with_auto
                    .as_ref()
                    .is_some_and(|auto| !auto.file_ids.contains_key(spec));
            spec_base.insert(spec.to_path_buf(), (target, use_auto));
        }
    }
    BaseSnapshots { bases, spec_base }
}

fn build_base_entry(path: &Path, modules: &dyn NavigationModules) -> Option<BaseEntry> {
    let mut evaluator = Evaluator::new(modules);
    let root_id = evaluator.load(path.to_path_buf())?;
    evaluator.settle();
    if evaluator.file_ids.is_empty() || evaluator.instances.all.len() >= MAX_SNAPSHOT_INSTANCES {
        return None;
    }
    let plain = Arc::new(OwnedEvaluator::from_evaluator(evaluator));
    let mut auto_eval = plain.to_evaluator(modules);
    let test_text = auto_eval.intern("test");
    let test_vals = auto_eval.export(root_id, test_text);
    let mut ran_auto = false;
    for value in test_vals.iter() {
        if let Value::Test(TestCall::Run, Some(test_site)) = value {
            auto_eval.run_automatic_fixtures(test_site);
            ran_auto = true;
        }
    }
    let with_auto = if ran_auto {
        auto_eval.settle();
        (auto_eval.instances.all.len() < MAX_SNAPSHOT_INSTANCES)
            .then(|| Arc::new(OwnedEvaluator::from_evaluator(auto_eval)))
    } else {
        None
    };
    Some(BaseEntry { plain, with_auto })
}

/// Evaluate `spec`, starting from its shared Phase 1 base snapshot when eligible.
pub fn evaluate_with_bases(
    spec: &Path,
    modules: &dyn NavigationModules,
    snapshots: &BaseSnapshots,
) -> Navigations {
    let base = snapshots.spec_base.get(spec).and_then(|(path, use_auto)| {
        let entry = snapshots.bases.get(path)?;
        let snapshot = if *use_auto {
            entry.with_auto.as_ref().unwrap_or(&entry.plain)
        } else {
            &entry.plain
        };
        (!snapshot.file_ids.contains_key(spec)).then_some(snapshot)
    });
    let mut evaluator = match base {
        Some(snapshot) => snapshot.to_evaluator(modules),
        None => Evaluator::new(modules),
    };
    finish_spec(&mut evaluator, spec)
}
