//! Finds the URLs the code reachable from one spec can open.

use super::ir::{entries, Expr, ExprId, FileNavigation, FunctionId, MODULE};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod builtins;
mod calls;
mod classes;
mod collections;
mod expressions;
mod fixtures;
mod instances;
mod members;
mod modules;
mod navigations;
mod registration;
mod state;
mod values;
use state::{Dependencies, Entry};
use values::{Arguments, Cell, FileId, Receiver, Site, TextId, Value, Values};

/// The files a spec can import. The caller owns parsing and resolution.
pub trait NavigationModules {
    /// The project file an import names, or `None` for an external package.
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf>;
    fn facts(&self, path: &Path) -> Option<&FileNavigation>;
}

/// What the code reachable from one spec opens.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Navigations {
    /// Values passed to `goto` that are a path or an absolute URL.
    pub urls: BTreeSet<String>,
    /// The file and line of each `goto` with an argument that is not readable.
    pub unreadable: BTreeSet<(PathBuf, u32)>,
    /// Each of `urls` with an unknown part, with the file and line of its `goto`.
    pub partial: BTreeSet<(String, PathBuf, u32)>,
}

/// Follow `spec` through its calls, imports, classes and fixtures.
pub fn evaluate(spec: &Path, modules: &dyn NavigationModules) -> Navigations {
    let mut evaluator = Evaluator::new(modules);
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

struct File<'m> {
    path: PathBuf,
    facts: &'m FileNavigation,
    /// The file this is a copy of, or the file itself.
    origin: FileId,
    /// The instance this copy runs for.
    owner: Option<instances::InstanceId>,
    imports: FxHashMap<TextId, Option<FileId>>,
    /// The evaluator's id of each text of the file, once it is needed.
    texts: Vec<TextId>,
    /// Where the result of each expression is, once it is computed.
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
}

struct Evaluator<'m> {
    modules: &'m dyn NavigationModules,
    files: Vec<File<'m>>,
    file_ids: FxHashMap<PathBuf, Option<FileId>>,
    instances: instances::Instances,
    texts: Vec<Cow<'m, str>>,
    text_ids: FxHashMap<Cow<'m, str>, TextId>,
    /// Values that writes, calls and fixtures accumulate. They only grow.
    cells: FxHashMap<Cell, Values>,
    /// The names written on each object, class or instance.
    fields: FxHashMap<Receiver, Vec<TextId>>,
    results: Vec<Entry>,
    /// Where the other results are.
    memo: FxHashMap<Memo, u32>,
    /// Functions the spec reaches, in the order it reaches them.
    reached: Vec<Site>,
    reached_set: FxHashSet<Site>,
    /// Values already handed to unknown code in this round.
    escaped: FxHashSet<Value>,
    /// What each round changed. The last one is the current round.
    changes: Vec<Dependencies>,
    /// What the result being computed read so far.
    read: Dependencies,
    use_types: bool,
    assume_unknown: bool,
    /// The first argument of each reached browser navigation.
    navigations: FxHashMap<Site, Values>,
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
            read: 0,
            use_types: false,
            assume_unknown: false,
            navigations: fx_map(),
        };
        let any = evaluator.intern(Cow::Borrowed("*"));
        debug_assert_eq!(any, state::ANY_MEMBER);
        evaluator
    }

    /// Repeat until nothing changes. Every set is bounded and only grows, so this
    /// ends.
    fn settle(&mut self) {
        loop {
            self.changes.push(0);
            self.escaped.clear();
            let mut next = 0;
            while let Some(&(file, function)) = self.reached.get(next) {
                next += 1;
                for effect in entries(&self.facts(file).effects, function) {
                    self.eval(file, effect);
                }
            }
            if self.changes.last() == Some(&0) {
                return;
            }
        }
    }

    fn reach(&mut self, file: FileId, function: FunctionId) {
        if self.reached_set.insert((file, function)) {
            self.reached.push((file, function));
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
            Expr::Array(_) => Values::one(Value::Array((file, id))),
            Expr::Function(function) => {
                Values::one(Value::Function((file, function), Receiver::None))
            }
            expression => self.memoized(Memo::Expression((file, id)), |evaluator| {
                evaluator.compute(file, id, expression)
            }),
        }
    }
}
