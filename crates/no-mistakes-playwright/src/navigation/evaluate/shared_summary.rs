//! Thread-local recursion guards and zero-evaluator static inertness checks for
//! shared module summaries and star-export routing.

use super::shared::{ModuleSummary, SharedModules};
use super::values::{Cell, Receiver};
use super::{Evaluator, NavigationModules};
use crate::navigation::ir::{entries, MODULE};
use no_mistakes_ts_facts::fx::{fx_set, FxHashSet};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::thread::LocalKey;

thread_local! {
    static IN_PROGRESS_SUMMARIES: RefCell<FxHashSet<PathBuf>> = RefCell::new(fx_set());
    static IN_PROGRESS_STAR_EXPORTS: RefCell<FxHashSet<PathBuf>> = RefCell::new(fx_set());
}

pub(super) struct CycleGuard {
    set: &'static LocalKey<RefCell<FxHashSet<PathBuf>>>,
    path: PathBuf,
}

impl CycleGuard {
    pub(super) fn enter_summary(path: &Path) -> Option<Self> {
        Self::enter(&IN_PROGRESS_SUMMARIES, path)
    }

    pub(super) fn enter_star_export(path: &Path) -> Option<Self> {
        Self::enter(&IN_PROGRESS_STAR_EXPORTS, path)
    }

    fn enter(set: &'static LocalKey<RefCell<FxHashSet<PathBuf>>>, path: &Path) -> Option<Self> {
        let entered = set.with(|active| active.borrow_mut().insert(path.to_path_buf()));
        entered.then(|| Self {
            set,
            path: path.to_path_buf(),
        })
    }
}

impl Drop for CycleGuard {
    fn drop(&mut self) {
        self.set.with(|active| {
            active.borrow_mut().remove(&self.path);
        });
    }
}

pub(super) enum StaticCheck {
    Inert,
    ReachesSpec,
    NotInert,
}

pub(super) fn check_statically_inert(
    shared: &SharedModules<'_>,
    path: &Path,
    visited: &mut FxHashSet<PathBuf>,
) -> StaticCheck {
    if shared.spec_set.contains(path) {
        return StaticCheck::ReachesSpec;
    }
    if !visited.insert(path.to_path_buf()) {
        return StaticCheck::Inert;
    }
    if shared
        .static_exports(path)
        .is_some_and(|exports| exports.is_inert)
    {
        return StaticCheck::Inert;
    }
    let Some(facts) = shared.facts(path) else {
        return if shared.is_unparsed(path) {
            StaticCheck::NotInert
        } else {
            StaticCheck::Inert
        };
    };
    if entries(&facts.effects, MODULE).len() > 0 {
        return StaticCheck::NotInert;
    }
    for specifier in &facts.side_effect_imports {
        let spec_text = facts.text(*specifier);
        if matches!(spec_text, "@playwright/test" | "playwright/test") {
            continue;
        }
        if let Some(target) = shared.resolve(spec_text, path) {
            match check_statically_inert(shared, &target, visited) {
                StaticCheck::Inert => {}
                other => return other,
            }
        }
    }
    StaticCheck::Inert
}

pub(super) fn compute_summary(shared: &SharedModules<'_>, path: &Path) -> ModuleSummary {
    let mut evaluator = Evaluator::new(shared, Some(shared));
    evaluator.abort_on_specs = Some(&shared.spec_set);
    let Some(root_file) = evaluator.load(path.to_path_buf()) else {
        return ModuleSummary {
            is_inert: !evaluator.hit_spec && evaluator.unparsed.is_empty(),
            reaches_spec: evaluator.hit_spec,
        };
    };
    evaluator.run_all_phases();
    if evaluator.hit_spec {
        return ModuleSummary {
            is_inert: false,
            reaches_spec: true,
        };
    }
    let is_inert = evaluator.navigations.is_empty()
        && evaluator.unparsed.is_empty()
        && evaluator
            .cells
            .keys()
            .all(|cell| cell_belongs_to_file(&evaluator, *cell, root_file));
    ModuleSummary {
        is_inert,
        reaches_spec: false,
    }
}

fn cell_belongs_to_file(evaluator: &Evaluator<'_>, cell: Cell, root_origin: u32) -> bool {
    let origin_matches = |file: u32| evaluator.files[file as usize].origin == root_origin;
    match cell {
        Cell::Parameter((file, _), _)
        | Cell::This((file, _))
        | Cell::Instances((file, _))
        | Cell::Items((file, _)) => origin_matches(file),
        Cell::Field(receiver, _) => match receiver {
            Receiver::Class((file, _)) | Receiver::Object((file, _)) => origin_matches(file),
            Receiver::Instance(instance) => origin_matches(evaluator.class_of(instance).0),
            Receiver::None => true,
        },
        Cell::Parents(_) | Cell::Fixture(_, _) | Cell::Option(_) => false,
    }
}
