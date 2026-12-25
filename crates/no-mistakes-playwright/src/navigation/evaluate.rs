//! Finds the URLs the code reachable from one spec can open.

use super::ir::{Expr, ExprId, FileNavigation, FunctionId, MODULE};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod builtins;
mod calls;
mod choices;
mod classes;
mod collections;
mod escape;
mod expressions;
mod fixtures;
mod instances;
mod members;
mod modules;
mod navigations;
mod registration;
mod setters;
mod shared;
mod shared_base;
mod shared_exports;
mod shared_prefix;
mod shared_summary;
mod state;
mod state_texts;
mod types;
mod values;
pub use navigations::Navigations;
use shared::SharedModules;
pub use shared_base::evaluate_specs;
use state::{Dependencies, Entry};
use types::{File, FixtureKey, Memo};
pub use types::{NavigationModules, StaticModuleExports};
use values::{Arguments, Cell, FileId, Receiver, Site, TextId, Value, Values};

/// Follow `spec` through its calls, imports, classes and fixtures.
pub fn evaluate(spec: &Path, modules: &dyn NavigationModules) -> Navigations {
    let mut evaluator = Evaluator::new(modules, None);
    if evaluator.load(spec.to_path_buf()).is_some() {
        evaluator.run_all_phases();
    }
    evaluator.navigations()
}

#[derive(Clone)]
struct Evaluator<'m> {
    modules: &'m dyn NavigationModules,
    shared: Option<&'m SharedModules<'m>>,
    files: Vec<File>,
    file_ids: FxHashMap<PathBuf, Option<FileId>>,
    instances: instances::Instances,
    texts: Vec<Arc<str>>,
    text_ids: FxHashMap<Arc<str>, TextId>,
    /// Values that writes, calls and fixtures accumulate. They only grow.
    cells: FxHashMap<Cell, Values>,
    /// The names written on each object, class or instance.
    fields: FxHashMap<Receiver, Vec<TextId>>,
    results: Vec<Entry>,
    /// Where the other results are.
    memo: FxHashMap<Memo, u32>,
    /// Functions the spec reaches, in the order it reaches them.
    reached: Vec<Site>,
    reached_state: Vec<(usize, Dependencies)>,
    reached_set: FxHashSet<Site>,
    /// Values already handed to unknown code in this round.
    escaped: FxHashSet<Value>,
    /// Test objects whose automatic fixtures already ran in this round.
    ran_auto_fixtures: FxHashSet<Site>,
    /// What each round changed. The last one is the current round.
    changes: Vec<Dependencies>,
    /// Union of `changes[r..last]` for each round `r`, for O(1) staleness checks.
    suffix_changes: Vec<Dependencies>,
    /// What the result being computed read so far.
    read: Dependencies,
    use_types: bool,
    assume_unknown: bool,
    /// The first argument of each reached browser navigation.
    navigations: FxHashMap<Site, Values>,
    /// Files the spec uses that do not parse.
    unparsed: BTreeSet<PathBuf>,
    /// When set, abort loading if any of these spec paths is reached.
    abort_on_specs: Option<&'m FxHashSet<PathBuf>>,
    hit_spec: bool,
}

impl<'m> Evaluator<'m> {
    fn new(modules: &'m dyn NavigationModules, shared: Option<&'m SharedModules<'m>>) -> Self {
        let mut evaluator = Self {
            modules,
            shared,
            files: Vec::new(),
            file_ids: fx_map(),
            instances: instances::Instances::default(),
            texts: Vec::new(),
            text_ids: fx_map(),
            cells: fx_map(),
            fields: fx_map(),
            results: Vec::new(),
            memo: fx_map(),
            reached: Vec::new(),
            reached_state: Vec::new(),
            reached_set: fx_set(),
            escaped: fx_set(),
            ran_auto_fixtures: fx_set(),
            changes: vec![0],
            suffix_changes: vec![0],
            read: 0,
            use_types: false,
            assume_unknown: false,
            navigations: fx_map(),
            unparsed: BTreeSet::new(),
            abort_on_specs: None,
            hit_spec: false,
        };
        let any = evaluator.intern("*");
        debug_assert_eq!(any, state::ANY_MEMBER);
        evaluator
    }

    fn run_all_phases(&mut self) {
        self.settle();
        // A declared type only speaks for a value nothing else explains, so it
        // waits until every value the code itself proves is known.
        self.use_types = true;
        self.settle_assumptions();
        // Values that are still missing come from code the analysis cannot see.
        self.assume_unknown = true;
        self.settle_assumptions();
    }

    /// Repeat until nothing changes. Every set is bounded and only grows, so this
    /// ends.
    fn settle(&mut self) {
        loop {
            if self.hit_spec {
                return;
            }
            self.start_round();
            let round = self.changes.len() - 1;
            self.escaped.clear();
            self.ran_auto_fixtures.clear();
            let mut next = 0;
            while let Some(&(file, function)) = self.reached.get(next) {
                if self.hit_spec {
                    return;
                }
                let idx = next;
                next += 1;
                let (last_round, last_read) = self.reached_state[idx];
                if self.unchanged_since(last_round, last_read) {
                    self.reached_state[idx].0 = round;
                    continue;
                }
                let outer_read = std::mem::take(&mut self.read);
                let range = state::entry_range(&self.facts(file).effects, function);
                for i in range {
                    let effect = self.facts(file).effects[i].1;
                    self.eval(file, effect);
                    if self.hit_spec {
                        self.read = outer_read;
                        return;
                    }
                }
                self.reached_state[idx] = (round, std::mem::replace(&mut self.read, outer_read));
            }
            if self.changes.last() == Some(&0) {
                return;
            }
        }
    }

    fn reach(&mut self, file: FileId, function: FunctionId) {
        if self.reached_set.insert((file, function)) {
            self.reached.push((file, function));
            self.reached_state.push((0, 0));
        }
    }

    fn eval(&mut self, file: FileId, id: ExprId) -> Values {
        match self.expression(file, id) {
            Expr::Unknown | Expr::Global(_) => Values::one(Value::Unknown),
            Expr::Undefined => Values::one(Value::Undefined),
            Expr::Text(text) => Values::one(Value::Text(self.text_id(file, text))),
            Expr::Parameter(function, index) => self.cell(Cell::Parameter((file, function), index)),
            Expr::This(function) => self.cell(Cell::This((file, function))),
            Expr::Object(_) => Values::one(Value::Object((file, id))),
            Expr::Array(_) | Expr::Rest => Values::one(Value::Array((file, id))),
            Expr::Function(function) => {
                Values::one(Value::Function((file, function), Receiver::None))
            }
            expression => self.memoized(Memo::Expression((file, id)), |evaluator| {
                evaluator.compute(file, id, expression)
            }),
        }
    }
}
