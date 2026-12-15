use super::*;
use crate::extract::extract_import_facts_from_program_with_source_and_demands;
use crate::extract::ImportFacts;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::cell::{Cell, RefCell};
thread_local! {
    static LEGACY: Cell<bool> = const { Cell::new(false) };
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static COUNTS: RefCell<[usize; 8]> = const { RefCell::new([0; 8]) };
    static PREFIXES: RefCell<Vec<(usize, Vec<usize>)>> = const { RefCell::new(Vec::new()) };
}
pub(super) fn legacy() -> bool {
    LEGACY.with(Cell::get)
}
pub(super) fn record(index: usize, amount: usize) {
    if ACTIVE.with(Cell::get) {
        COUNTS.with(|v| v.borrow_mut()[index] += amount);
    }
}
pub(super) fn prefix(limit: usize, ids: impl Iterator<Item = usize>) {
    if ACTIVE.with(Cell::get) {
        PREFIXES.with(|v| v.borrow_mut().push((limit, ids.collect())));
    }
}
struct Mode(bool);
impl Drop for Mode {
    fn drop(&mut self) {
        LEGACY.with(|v| v.set(self.0));
        ACTIVE.with(|v| v.set(false));
    }
}
type CollectedOrigins = (ImportFacts, [usize; 8], Vec<(usize, Vec<usize>)>);
fn collect(name: &str, demand: bool, old: bool) -> CollectedOrigins {
    let _mode = Mode(LEGACY.with(|v| v.replace(old)));
    COUNTS.with(|v| *v.borrow_mut() = [0; 8]);
    PREFIXES.with(|v| v.borrow_mut().clear());
    ACTIVE.with(|v| v.set(true));
    let root = crate::test_support::rule_fixture_root("query-reached-per-item")
        .with_file_name("provenance-fixture");
    let path = root.join("src/nested-receiver-containers").join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = Allocator::default();
    let parsed =
        oxc_parser::Parser::new(&allocator, &source, SourceType::from_path(&path).unwrap()).parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "{name}: {:?}",
        parsed.diagnostics
    );
    let facts = extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        &source,
        false,
        false,
        demand,
    );
    let counts = COUNTS.with(|v| *v.borrow());
    let prefixes = PREFIXES.with(|v| std::mem::take(&mut *v.borrow_mut()));
    (facts, counts, prefixes)
}
#[test]
fn root_possible_hot_work_guard() {
    let (facts, counts, _) = collect("mutable-root-scale.mts", true, false);
    eprintln!("ACTUAL_POSSIBLE_HOT {counts:?}");
    assert_eq!(facts.value_flow.receiver_only_origins, 129);
    assert_eq!(facts.value_flow.receiver_only_nodes, 129);
    assert_eq!(counts[0], 129, "all unique arena leaf pushes retained");
    // Execute actual old Vec first: its buffer-growth budget must fail, while
    // the candidate still retains every occurrence and each exact prefix.
    assert_eq!(
        counts[4], 0,
        "ROOT_POSSIBLE_BUFFER_BUDGET: hot consecutive history"
    );
    assert_eq!((counts[1], counts[2], counts[3]), (1, 128, 0));
    eprintln!(
        "ACTUAL_POSSIBLE_LAYOUT header={} root_states={}",
        size_of::<PossibleOrigins>(),
        size_of::<super::super::RootStates>()
    );
}
#[test]
fn root_possible_fullfacts_and_foreign_prefix_oracle() {
    for name in [
        "mutable-root-scale.mts",
        "mutable-root-range-sparse.mts",
        "mutable-pattern-future-foreign-32.mts",
        "mutable-pattern-future-foreign-128.mts",
        "mutable-pattern-deferred-diamond.mts",
        "mutable-let-cycle.mts",
        "mutable-let-conditional-root.mts",
        "mutable-let-foreign-root.mts",
        "mutable-let-pattern-rhs-rebind.mts",
        "mutable-let-pattern-lhs-rebind.mts",
        "mutable-pattern-cold-class-scale.mts",
        "mutable-root-target-metadata.ts",
    ] {
        for demand in [false, true] {
            let (old, _, old_prefixes) = collect(name, demand, true);
            let (new, counts, new_prefixes) = collect(name, demand, false);
            assert_eq!(
                old_prefixes, new_prefixes,
                "exact actual prefix IDs and boundary {name}, demand={demand}"
            );
            assert_eq!(old, new, "full ImportFacts {name}, demand={demand}");
            if name == "mutable-root-range-sparse.mts" && demand {
                eprintln!("ACTUAL_POSSIBLE_SPARSE {counts:?}");
                // Module providers now use shared interval preparation instead
                // of replaying the acquisition's foreign-origin prefix.
                assert!(
                    counts[3] > 0 && counts[5..] == [0, 0, 0],
                    "sparse promotion retained while module-prefix replay stays cold: {counts:?}"
                );
                assert_eq!(new.value_flow.module_provider_work, [1, 3, 1]);
            }
            eprintln!("POSSIBLE_FACTS_PARITY {name} demand={demand}");
        }
    }
}
#[test]
fn root_possible_exact_prefixes_match_vec_after_every_push() {
    for ids in [
        vec![],
        vec![0],
        vec![4, 5, 6],
        vec![0, 2, 3, 9],
        vec![10, 12, 20],
        vec![usize::MAX - 2, usize::MAX - 1],
    ] {
        let mut actual = PossibleOrigins::default();
        let mut old = Vec::new();
        for id in ids {
            old.push(id);
            actual.push(id);
            for limit in [
                0,
                1,
                2,
                4,
                5,
                6,
                7,
                10,
                12,
                13,
                21,
                usize::MAX - 1,
                usize::MAX,
            ] {
                let end = old.partition_point(|id| *id < limit);
                assert_eq!(
                    actual.before(limit).collect::<Vec<_>>(),
                    old[..end],
                    "limit={limit}"
                );
            }
        }
    }
}
#[test]
fn root_possible_overflow_is_checked_before_mutation() {
    let mut actual = PossibleOrigins::default();
    actual.push(5);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| actual.push(usize::MAX)));
    assert!(result.is_err());
    assert_eq!(actual.before(usize::MAX).collect::<Vec<_>>(), vec![5]);
    assert_eq!(size_of::<PossibleOrigins>(), size_of::<Vec<usize>>());
}
#[test]
fn sparse_origin_stores_vec_header_inline_without_boxing() {
    let _mode = Mode(LEGACY.with(|v| v.replace(false)));
    COUNTS.with(|v| *v.borrow_mut() = [0; 8]);
    ACTIVE.with(|v| v.set(true));

    let mut origins = PossibleOrigins::default();
    origins.push(1);
    origins.push(3);
    let PossibleOrigins::Sparse(ref values) = origins else {
        panic!("expected sparse promotion after gap");
    };
    // Deref coercion to `&Vec<usize>` points inside `origins` for an inline
    // `Sparse(Vec<usize>)`, but onto the heap outside `origins` if a
    // `Box<Vec<usize>>` wrapper is reintroduced.
    let header: &Vec<usize> = values;
    let outer_start = std::ptr::from_ref(&origins).addr();
    let outer_end = outer_start + size_of::<PossibleOrigins>();
    let header_start = std::ptr::from_ref(header).addr();
    let header_end = header_start + size_of::<Vec<usize>>();
    assert!(
        header_start >= outer_start && header_end <= outer_end,
        "sparse Vec header must live inline inside PossibleOrigins ({outer_start:#x}..{outer_end:#x}), got {header_start:#x}..{header_end:#x}"
    );
    assert_eq!(size_of::<PossibleOrigins>(), size_of::<Vec<usize>>());
    assert!(
        header.capacity() >= 4,
        "sparse promotion should pre-size short histories to at least 4"
    );

    origins.push(5);
    origins.push(7);
    let counts = COUNTS.with(|v| *v.borrow());
    assert_eq!(
        counts[4], 1,
        "short sparse history should allocate one leaf buffer without growing: {counts:?}"
    );
    assert_eq!(
        origins.before(usize::MAX).collect::<Vec<_>>(),
        vec![1, 3, 5, 7]
    );
}
