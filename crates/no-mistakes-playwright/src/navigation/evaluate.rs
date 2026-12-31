//! Finds the URLs the code reachable from one spec can open.

use super::ir::FileNavigation;
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// Count distinct function bodies (including module initializers and per-instance
// copies), so reusing a shared base costs the same as visiting it in the spec.
pub const FUNCTION_LIMIT: usize = 4096;

mod access;
mod builtins;
mod calls;
mod choices;
mod classes;
mod collections;
mod escape;
mod eval;
mod expressions;
mod fixtures;
mod helper_argument;
mod instances;
mod members;
mod modules;
mod navigations;
mod playwright;
mod registration;
mod setters;
mod snapshot;
mod state;
#[cfg(test)]
mod tests;
mod values;
pub use navigations::Navigations;
pub use snapshot::{evaluate_with_bases, prepare_shared_bases, BaseSnapshots};
use state::{Dependencies, Entry};
use values::{Arguments, Cell, FileId, Receiver, Site, TextId, Value, Values};

/// The files a spec can import. The caller owns parsing and resolution.
pub trait NavigationModules {
    fn navigation_helpers(&self) -> &[String] {
        &[]
    }
    fn unresolved_mount(&self) -> bool {
        false
    }
    /// The project file an import names, or `None` for an external package.
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf>;
    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>>;
    /// Whether `path` has no facts because it does not parse.
    fn is_unparsed(&self, path: &Path) -> bool;
}

/// Follow `spec` through its calls, imports, classes and fixtures.
pub fn evaluate(spec: &Path, modules: &dyn NavigationModules) -> Navigations {
    let mut evaluator = Evaluator::new(modules);
    finish_spec(&mut evaluator, spec)
}

fn finish_spec(evaluator: &mut Evaluator<'_>, spec: &Path) -> Navigations {
    if evaluator.load(spec.to_path_buf()).is_some() {
        evaluator.settle();
        // A declared type only speaks for a value nothing else explains, so it
        // waits until every value the code itself proves is known.
        evaluator.use_types = true;
        evaluator.settle_assumptions();
        // Values that are still missing come from code the analysis cannot see.
        evaluator.assume_unknown = true;
        evaluator.settle_assumptions();
    }
    evaluator.navigations()
}

#[derive(Clone)]
struct File {
    path: PathBuf,
    facts: Arc<FileNavigation>,
    /// The file this is a copy of, or the file itself.
    origin: FileId,
    /// The instance this copy runs for.
    owner: Option<instances::InstanceId>,
    imports: FxHashMap<TextId, Option<FileId>>,
    /// The evaluator's id of each text of the file, once it is needed.
    texts: Vec<TextId>,
    /// Where the result of each expression is, once it is computed.
    /// Empty for large files and instance copies, which fall back to `memo`.
    results: Vec<u32>,
}

/// A fixture as the tests of `root` see it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FixtureKey {
    root: Option<Site>,
    /// The test object whose definitions apply first.
    level: Option<Site>,
    name: TextId,
    /// Skip the definition of `level`, because that one is asking.
    overridden: bool,
}

/// A result that is computed at most once in a round.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Memo {
    Expression(Site),
    Variable(Site),
    Export(FileId, TextId),
    Property(Site, TextId),
    Members(Value),
    Items(Site),
    /// A fixture of the first test object, looked up from the second one.
    Fixture(FixtureKey),
    AutoFixtures(Site),
}

#[derive(Clone, Copy)]
struct ReachedFunction {
    site: Site,
    last_round: usize,
    read: Dependencies,
}

#[derive(Clone)]
struct Evaluator<'m> {
    modules: &'m dyn NavigationModules,
    files: Vec<File>,
    file_ids: FxHashMap<PathBuf, Option<FileId>>,
    instances: instances::Instances,
    texts: Vec<String>,
    text_ids: FxHashMap<String, TextId>,
    /// Values that writes, calls and fixtures accumulate. They only grow.
    cells: FxHashMap<Cell, Values>,
    /// The names written on each object, class or instance.
    fields: FxHashMap<Receiver, Vec<TextId>>,
    results: Vec<Entry>,
    /// Where the other results are.
    memo: FxHashMap<Memo, u32>,
    /// Functions the spec reaches, in the order it reaches them.
    reached: Vec<ReachedFunction>,
    reached_set: FxHashSet<Site>,
    /// Values already handed to unknown code in this round.
    escaped: FxHashSet<Value>,
    /// What each round changed. The last one is the current round.
    changes: Vec<Dependencies>,
    /// Cumulative OR of `changes[r..current_round]` for O(1) staleness checks.
    changed_since: Vec<Dependencies>,
    /// What the result being computed read so far.
    read: Dependencies,
    use_types: bool,
    assume_unknown: bool,
    /// The first argument of each reached browser navigation.
    navigations: FxHashMap<Site, (Values, bool)>,
    has_base_override: bool,
    /// Files the spec uses that do not parse.
    unparsed: BTreeSet<PathBuf>,
}

impl<'m> Evaluator<'m> {
    fn new(modules: &'m dyn NavigationModules) -> Self {
        let mut evaluator = Self {
            modules,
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
            reached_set: fx_set(),
            escaped: fx_set(),
            changes: vec![0],
            changed_since: vec![0],
            read: 0,
            use_types: false,
            assume_unknown: false,
            navigations: fx_map(),
            has_base_override: false,
            unparsed: BTreeSet::new(),
        };
        let any = evaluator.intern("*");
        debug_assert_eq!(any, state::ANY_MEMBER);
        evaluator
    }
}
