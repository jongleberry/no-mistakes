use super::counter::VISITS;
use super::SiteArg;
use crate::embedded::helpers::program::exec::{run, Callee, Callees};
use crate::embedded::helpers::program::CallArg;
use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

fn extract(case: &str, file: &str) -> EmbeddedSqlFileFacts {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag")
        .join(format!("helper-{case}"))
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@data-stores/psql", &[]),
    )
}

struct Helpers<'a>(&'a str);

impl Callees for Helpers<'_> {
    fn call(&mut self, name: &str, args: &[SiteArg], strict: bool) -> Callee {
        let facts = extract(self.0, "inner.mts");
        let program = &facts.exported_programs[name];
        Callee::Done(run(program, args, None, self, strict).unwrap())
    }

    fn keeps_builders(&mut self, _: &str, _: &[CallArg]) -> bool {
        false
    }
}

#[test]
fn shared_arguments_bound_work_through_helper_calls() {
    for case in ["whole", "member", "array", "forward", "import", "append"] {
        VISITS.set(Some(0));
        let root = extract(case, "root.mts");
        let helper = extract(case, "helper.mts");
        let site = root
            .pending_imported
            .iter()
            .flat_map(|p| &p.sites)
            .map(|(_, site)| site)
            .find(|site| site.local == "build");
        let site = site.expect("pending build call");
        let arg = &site.args[0];
        assert_eq!(arg.holds_imported(), case == "import", "{case}");
        assert!(!arg.holds_hidden());
        let resolved = SiteArg::resolve_imports(&site.args, |_| SiteArg::Scalar);
        let rebuilt = SiteArg::resolve_imports(&resolved, |_| unreachable!());
        // Formatting the whole DAG on failure would expand every path.
        assert!(
            resolved.eq(&rebuilt),
            "{case} changed during a second resolution"
        );
        let SiteArg::Object(props) = &resolved[0] else {
            panic!("{case}")
        };
        let left = super::Container::node(&props[0].1).expect("first shared child");
        let right = super::Container::node(&props[1].1).expect("second shared child");
        assert_eq!(left, right, "{case} lost sharing during resolution");
        let hash = |args: &[SiteArg]| {
            let mut h = DefaultHasher::new();
            args.hash(&mut h);
            h.finish()
        };
        assert_eq!(hash(&resolved), hash(&rebuilt));
        let program = &helper.exported_programs["build"];
        let answer = run(program, &resolved, None, &mut Helpers(case), true);
        let outcomes = answer.unwrap_or_else(|| panic!("{case}"));
        let [outcome] = outcomes.as_slice() else {
            panic!("{case}")
        };
        let crate::embedded::helpers::program::exec::Ret::Sql(text) = &outcome.ret else {
            panic!("{case}")
        };
        assert!(text.sql.starts_with("SELECT 1"), "{case}");
        if case == "append" {
            assert!(text.sql.contains("/* probe */ SELECT 1"));
        }
        let visits = VISITS.replace(None).unwrap();
        assert!(visits >= 31, "{case}");
    }
}

#[test]
fn cache_keys_compare_contents_independently_of_sharing() {
    let object = || {
        SiteArg::OpenObject(
            vec![
                ("flag".into(), SiteArg::Bool(true)),
                ("name".into(), SiteArg::Literal("x".into())),
                ("import".into(), SiteArg::Imported("q".into())),
                ("extra".into(), SiteArg::Hidden),
            ]
            .into(),
        )
    };
    let first = object();
    let shared = SiteArg::Array(vec![first.clone(), first].into());
    let independent = SiteArg::Array(vec![object(), object()].into());
    let mut keys = crate::fx::FxHashSet::default();
    keys.insert(shared);
    assert!(keys.contains(&independent));
    assert!(!keys.contains(&SiteArg::Array(vec![object(), SiteArg::Null].into())));
    let settled = SiteArg::resolve_imports(&[independent], |_| SiteArg::Undefined);
    assert!(settled[0].holds_hidden());
    assert!(!settled[0].holds_imported());
}

#[test]
fn shared_pair_fixtures_bound_arm_comparisons_and_merges() {
    for case in ["unused", "read", "nested", "assigned", "wrapped", "call"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/performance/annotation-shared-record-dag")
            .join(format!("pair-{case}/root.mts"));
        let source = std::fs::read_to_string(&path).unwrap();
        VISITS.set(Some(0));
        let facts = extract_embedded_sql_from_source(
            &path,
            &source,
            &EmbeddedSqlOptions::configured("@data-stores/psql", &[]),
        );
        let work = VISITS.replace(None).unwrap();
        assert_eq!(facts.calls.len(), 1, "{case}");
        assert!((25..=8 * 25).contains(&work), "{case}: {work} visits");
    }
}

#[test]
fn shared_choice_and_call_children_settle_once() {
    let call =
        SiteArg::ImportedCall(("lookup".into(), vec![SiteArg::Imported("id".into())]).into());
    let choice = SiteArg::Choice(vec![call.clone(), call, SiteArg::Spread].into());
    let root = (0..30).fold(choice, |child, _| {
        SiteArg::Array(vec![child.clone(), child].into())
    });
    VISITS.set(Some(0));
    assert!(root.holds_choice() && root.holds_imported() && root.holds_hidden());
    assert!(!root.holds_fragment());
    let mut lookups = 0;
    let args = [root];
    let settled = SiteArg::resolve_imports_with(&args, false, |arg, children| {
        lookups += 1;
        if matches!(arg, SiteArg::ImportedCall(_)) {
            assert_eq!(children, &[SiteArg::ProvenScalar]);
        }
        SiteArg::ProvenScalar
    });
    assert_eq!(lookups, 2);
    assert!(!settled[0].holds_imported());
    assert!(settled[0].holds_hidden());
    let collapsed = SiteArg::resolve_imports_with(&args, true, |_, _| unreachable!());
    assert!(!collapsed[0].holds_choice());
    assert!(collapsed[0].holds_hidden());
    assert!(VISITS.replace(None).unwrap() <= 10 * 32);
}

#[test]
fn repeated_written_imports_settle_once_per_shared_value() {
    let leaf = SiteArg::WrittenImports(vec!["page".into()].into());
    let root = (0..30).fold(leaf, |child, _| {
        SiteArg::Object(vec![("x".into(), child.clone()), ("y".into(), child)].into())
    });
    assert!(root.holds_imported());
    let mut lookups = 0;
    let result = SiteArg::resolve_imports_with(&[root], false, |arg, _| {
        assert!(matches!(arg, SiteArg::WrittenImports(_)));
        lookups += 1;
        SiteArg::ProvenScalar
    });
    assert_eq!(lookups, 1);
    assert!(result[0].is_data());
}

#[test]
fn a_previous_reader_is_part_of_the_helper_cache_key() {
    let after = |callee: &str, field: &str| {
        let fields = vec![("filter".into(), SiteArg::Imported(field.into()))];
        SiteArg::AfterRead((callee.into(), SiteArg::Object(fields.into())).into())
    };
    let mut keys = std::collections::HashSet::new();
    assert!(keys.insert(after("list", "active")));
    assert!(!keys.insert(after("list", "active")));
    assert!(keys.insert(after("replace", "active")));
    assert!(keys.insert(after("list", "locked")));
}
