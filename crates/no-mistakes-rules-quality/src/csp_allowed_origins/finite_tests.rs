use super::finite::{
    combine_choice, combine_concat, ExpandResult, FiniteExpr, PrefixExpand, MAX_FINITE_ALTERNATIVES,
};
use super::{CollectedOrigins, CspFacts, FileFacts};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct MemFacts(BTreeMap<PathBuf, CollectedOrigins>);

impl CspFacts for MemFacts {
    fn get(&self, path: &Path) -> Option<FileFacts<'_>> {
        self.0.get(path).map(|origins| FileFacts {
            parse_error: None,
            origins,
        })
    }

    fn is_indexable(&self, _path: &Path) -> bool {
        true
    }
}

fn range_vals(prefix: &str, start: usize, end: usize) -> Vec<String> {
    (start..=end).map(|i| format!("{prefix}{i}")).collect()
}

#[test]
fn combine_choice_and_concat_dedup_and_enforce_limit() {
    let deduped = combine_choice(vec!["a".into()], vec!["a".into(), "b".into()]).unwrap();
    assert_eq!(deduped, vec!["a", "b"]);

    let full = range_vals("v", 0, MAX_FINITE_ALTERNATIVES - 1);
    assert!(combine_choice(full.clone(), vec!["overflow".into()]).is_none());

    let pairs = combine_concat(&["a".into(), "a".into()], &["1".into(), "2".into()]).unwrap();
    assert_eq!(pairs, vec!["a1", "a2"]);
    assert!(combine_concat(&full, &["x".into(), "y".into()]).is_none());
}

#[test]
fn finite_expr_combines_and_expands_deferred_and_depth_limit() {
    let imp = FiniteExpr::Imported {
        module: PathBuf::from("/app/hosts.ts"),
        export_name: "HOST".into(),
    };
    let concat = FiniteExpr::concat(
        FiniteExpr::concat(FiniteExpr::literal("pre/".into()), imp.clone()).unwrap(),
        FiniteExpr::concat(FiniteExpr::literal("/mid".into()), imp.clone()).unwrap(),
    )
    .unwrap();
    let choice = FiniteExpr::choice(
        FiniteExpr::choice(FiniteExpr::literal("x".into()), imp.clone()).unwrap(),
        FiniteExpr::choice(imp.clone(), FiniteExpr::literal("y".into())).unwrap(),
    )
    .unwrap();

    let mut host_origins = CollectedOrigins::default();
    host_origins
        .const_finite_string_exports
        .insert("HOST".into(), vec!["a".into(), "b".into()]);
    let mut map = BTreeMap::new();
    map.insert(PathBuf::from("/app/hosts.ts"), host_origins);
    let facts = MemFacts(map);

    assert_eq!(
        concat.expand(&facts).unwrap(),
        vec!["pre/a/mida", "pre/a/midb", "pre/b/mida", "pre/b/midb"]
    );
    assert_eq!(choice.expand(&facts).unwrap(), vec!["x", "a", "b", "y"]);

    let missing = FiniteExpr::Imported {
        module: PathBuf::from("/app/missing.ts"),
        export_name: "X".into(),
    };
    assert_eq!(missing.expand_status(&facts), ExpandResult::Unknown);
    assert!(missing.expand(&facts).is_none());

    let mut deep = FiniteExpr::literal("x".into());
    for _ in 0..20 {
        deep = FiniteExpr::Choice(vec![deep]);
    }
    assert_eq!(deep.expand_status(&facts), ExpandResult::Overflow);
    assert!(deep.expand(&facts).is_none());
}

#[test]
fn expand_status_reports_overflow_across_imported_local_and_prefix_fallback() {
    let module = PathBuf::from("/app/overflow.ts");
    let mut origins = CollectedOrigins::default();
    origins
        .const_finite_string_exports
        .insert("NINE_A".into(), range_vals("h", 1, 9));
    origins
        .const_finite_string_exports
        .insert("EIGHT_B".into(), range_vals("h", 10, 17));
    origins
        .const_finite_string_exports
        .insert("OVERLAP_B".into(), range_vals("h", 8, 16));
    origins
        .const_finite_string_exports
        .insert("SEVENTEEN".into(), range_vals("h", 1, 17));
    let mut map = BTreeMap::new();
    map.insert(module.clone(), origins);
    let facts = MemFacts(map);

    let nine_a = FiniteExpr::Imported {
        module: module.clone(),
        export_name: "NINE_A".into(),
    };
    let eight_b = FiniteExpr::Imported {
        module: module.clone(),
        export_name: "EIGHT_B".into(),
    };
    let overlap_b = FiniteExpr::Imported {
        module: module.clone(),
        export_name: "OVERLAP_B".into(),
    };
    let seventeen = FiniteExpr::Imported {
        module: module.clone(),
        export_name: "SEVENTEEN".into(),
    };
    let missing = FiniteExpr::Imported {
        module,
        export_name: "MISSING".into(),
    };

    assert_eq!(
        FiniteExpr::Values(range_vals("v", 1, 17)).expand_status(&facts),
        ExpandResult::Overflow
    );
    assert_eq!(seventeen.expand_status(&facts), ExpandResult::Overflow);
    assert_eq!(
        FiniteExpr::choice(nine_a.clone(), eight_b.clone())
            .unwrap()
            .expand_status(&facts),
        ExpandResult::Overflow
    );
    assert_eq!(
        FiniteExpr::choice(nine_a.clone(), FiniteExpr::Values(range_vals("h", 10, 17)))
            .unwrap()
            .expand_status(&facts),
        ExpandResult::Overflow
    );
    assert_eq!(
        FiniteExpr::Choice(vec![missing.clone(), nine_a.clone(), eight_b]).expand_status(&facts),
        ExpandResult::Overflow
    );
    assert!(matches!(
        FiniteExpr::choice(nine_a.clone(), overlap_b)
            .unwrap()
            .expand_status(&facts),
        ExpandResult::Values(v) if v.len() == 16
    ));
    let overflow_concat =
        FiniteExpr::concat(FiniteExpr::literal("https://h1.example/".into()), seventeen).unwrap();
    assert!(matches!(
        overflow_concat.expand_with_prefix_fallback(&facts),
        PrefixExpand::Failed
    ));
    let unknown_concat =
        FiniteExpr::concat(FiniteExpr::literal("https://h1.example/".into()), missing).unwrap();
    assert!(matches!(
        unknown_concat.expand_with_prefix_fallback(&facts),
        PrefixExpand::PartialPrefix(p) if p == ["https://h1.example/"]
    ));
    let direct_concat = FiniteExpr::Concat(vec![
        FiniteExpr::Values(range_vals("a", 1, 5)),
        FiniteExpr::Values(range_vals("b", 1, 5)),
    ]);
    assert_eq!(direct_concat.expand_status(&facts), ExpandResult::Overflow);
    assert!(matches!(
        direct_concat.expand_with_prefix_fallback(&facts),
        PrefixExpand::Failed
    ));
}
