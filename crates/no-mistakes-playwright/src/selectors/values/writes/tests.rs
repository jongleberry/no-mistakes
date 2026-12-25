use super::of;
use crate::selectors::extract_app_selectors;
use crate::selectors::values::{collect_static_export_values, Access, FileValues};
use crate::test_support::fixture_path;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn snippet(name: &str) -> PathBuf {
    normalize_path(&fixture_path(&["ast-snippets", "selectors", name]))
}

#[test]
fn member_writes_through_satisfies_are_recorded_with_quiet_twins() {
    let path = snippet("satisfies-write.tsx");
    let source = std::fs::read_to_string(&path).unwrap();
    let member_flags = crate::ast::with_program(&path, &source, |program, _| {
        let values = FileValues::new(&path, program);
        let semantic = values.semantic();
        let scoping = semantic.scoping();
        let flag = |name: &str| {
            let symbol = scoping
                .find_binding(scoping.root_scope_id(), name.into())
                .unwrap();
            let writes = of(semantic, symbol);
            (writes.member, writes.keys.contains("save"))
        };
        (
            flag("WRITTEN"),
            flag("READ_ONLY"),
            flag("ASSIGNED"),
            flag("ASSIGNED_SOURCE"),
        )
    })
    .unwrap();
    assert_eq!(
        member_flags,
        ((true, true), (false, false), (true, false), (false, false))
    );

    let attrs: Vec<String> = [
        "data-written",
        "data-written-any",
        "data-kept",
        "data-read",
        "data-assigned",
        "data-source",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let selectors = extract_app_selectors(&path, &source, &attrs, &BTreeMap::new()).unwrap();
    let by_attr = |name: &str| -> Vec<_> {
        let mut found: Vec<_> = selectors
            .iter()
            .filter(|s| s.attribute == name)
            .map(|s| (s.display_value(), s.certainty))
            .collect();
        found.sort();
        found
    };
    assert_eq!(
        by_attr("data-written"),
        vec![("{WRITTEN.save}".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-written-any"),
        vec![
            ("satisfies-other".to_string(), Certainty::Sure),
            ("satisfies-written".to_string(), Certainty::Partial),
        ]
    );
    assert_eq!(
        by_attr("data-kept"),
        vec![("satisfies-kept".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-read"),
        vec![("satisfies-kept".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-assigned"),
        vec![("{ASSIGNED.save}".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-source"),
        vec![("satisfies-source".to_string(), Certainty::Sure)]
    );
}

#[test]
fn member_writes_through_angle_bracket_type_assertions_are_recorded() {
    let path = snippet("type-assertion-write.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let exports = crate::ast::with_program(&path, &source, |program, _| {
        collect_static_export_values(&FileValues::new(&path, program))
    })
    .unwrap();
    assert!(exports
        .read("ASSERTED_WRITTEN", &Access::Member("save".to_string()))
        .is_empty());
    let mut members: Vec<_> = exports
        .read("ASSERTED_WRITTEN", &Access::Members)
        .into_iter()
        .map(|v| (v.text, v.certainty))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        members,
        vec![
            ("asserted-other".to_string(), Certainty::Sure),
            ("asserted-written".to_string(), Certainty::Partial),
        ]
    );
    let kept = exports.read("ASSERTED_KEPT", &Access::Member("save".to_string()));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].text, "asserted-kept");
    assert_eq!(kept[0].certainty, Certainty::Sure);
}
