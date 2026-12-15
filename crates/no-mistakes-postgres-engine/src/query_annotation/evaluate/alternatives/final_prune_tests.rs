use super::super::final_prune;
use super::{Path, PathBuf, Value};
use crate::fx::FxHashMap;
use crate::query_annotation::evaluate::{File, Scope};
use crate::query_annotation::modules::Module;
use crate::{query_annotation, EmbeddedSqlOptions};
use no_mistakes_ts_facts::extract::ImportFacts as TsFileFacts;
use std::cell::Cell;

thread_local! {
    static MODE: Cell<(bool, usize)> = const { Cell::new((false, 0)) };
}
pub(super) fn original_prune() -> bool {
    MODE.with(|mode| mode.get().0)
}
pub(super) fn record_reuse() {
    MODE.with(|mode| {
        let (old, count) = mode.get();
        mode.set((old, count + 1));
    });
}
struct Guard((bool, usize));
impl Guard {
    fn new(original: bool) -> Self {
        Self(MODE.with(|mode| mode.replace((original, 0))))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        MODE.with(|mode| mode.set(self.0));
    }
}
fn resolve(_: &str, _: &Path) -> Option<PathBuf> {
    None
}
type TestEvaluator<'a> = final_prune::Evaluator<'a, fn(&str, &Path) -> Option<PathBuf>>;
fn evaluator<'a>(files: &'a FxHashMap<PathBuf, File<'a>>) -> TestEvaluator<'a> {
    final_prune::Evaluator {
        files,
        resolve,
        events: Default::default(),
        event_log: Default::default(),
        scopes: Vec::new(),
        modules: Default::default(),
        active_module_initials: Default::default(),
        transient_roots: Default::default(),
        active_callback_functions: Default::default(),
        active_callback_executions: Default::default(),
        untrusted_array_intrinsics: false,
        next_builder: 0,
        builder_tags: Default::default(),
        invalidated_builders: Default::default(),
        exposed_record_identities: Default::default(),
        builder_updates: Default::default(),
        captured_bindings: Default::default(),
        captured_binding_readers: Default::default(),
        mapped_argument_owners: Default::default(),
        mapped_parameter_indices: Default::default(),
        deleted_argument_slots: Default::default(),
        mapped_arguments: Default::default(),
        fresh_mapped_parameters: Default::default(),
        fresh_mapped_argument_bindings: Default::default(),
        argument_objects: Default::default(),
        argument_extra_slots: Default::default(),
        definite_deleted_argument_slots: Default::default(),
        recreated_argument_slots: Default::default(),
        disconnected_argument_slots: Default::default(),
    }
}
fn evaluate(evaluator: &mut TestEvaluator<'_>, path: &Path, original: bool) -> (u64, usize) {
    let _mode = Guard::new(original);
    let observer = no_mistakes_rule_kernel::diagnostics::InvocationObserver::new(true);
    let _observer =
        no_mistakes_rule_kernel::diagnostics::InvocationGuard::install(observer.clone());
    evaluator.module_environment(path);
    let walks = observer
        .snapshot()
        .work
        .get("postgres.annotation.reachability_walks")
        .copied()
        .unwrap_or(0);
    (walks, MODE.with(|mode| mode.get().1))
}
fn compare(name: &str) -> ((u64, usize), (u64, usize)) {
    let path = crate::test_support::rule_fixture_root("postgres-require-query-annotation")
        .join("helper-tracing-alternative-callback/src")
        .join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@app/db", &[]);
    let facts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        query_annotation::collect(program, &source, &options)
    })
    .unwrap();
    let files = FxHashMap::from_iter([(
        path.clone(),
        File {
            facts: &facts,
            module: std::sync::Arc::new(Module::new(TsFileFacts::default().into())),
            executors: Default::default(),
        },
    )]);
    let (mut old, mut new) = (evaluator(&files), evaluator(&files));
    let before = evaluate(&mut old, &path, true);
    let after = evaluate(&mut new, &path, false);
    assert!(old.scopes == new.scopes, "all scope values");
    macro_rules! equal { ($($field:ident),+ $(,)?) => { $(assert!(old.$field == new.$field, "{}", stringify!($field));)+ }; }
    equal!(
        events,
        modules,
        active_callback_functions,
        active_callback_executions,
        untrusted_array_intrinsics,
        next_builder,
        invalidated_builders,
        builder_updates,
        captured_bindings,
        captured_binding_readers,
        mapped_argument_owners,
        mapped_parameter_indices,
        deleted_argument_slots,
        mapped_arguments,
        fresh_mapped_parameters,
        fresh_mapped_argument_bindings,
        argument_objects,
        argument_extra_slots,
        definite_deleted_argument_slots,
        recreated_argument_slots,
        disconnected_argument_slots
    );
    assert!(old.active_module_initials.is_empty() && new.active_module_initials.is_empty());
    assert!(old.transient_roots.is_empty() && new.transient_roots.is_empty());
    assert!(
        new.next_builder >= 32,
        "saved fixture must create real speculative identities"
    );
    (before, after)
}

mod parity;
