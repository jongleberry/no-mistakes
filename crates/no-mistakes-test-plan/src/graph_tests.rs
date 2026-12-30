use super::*;
use no_mistakes_core::tests::{
    Confidence, ImpactReason, ResourceCallSite, SelectedTest, TestPlan, Warning,
};

fn resource_detail(line: u32) -> ImpactEdgeDetail {
    ImpactEdgeDetail::Resource {
        consumer_file: "src/load-schema.ts".to_string(),
        call_sites: vec![ResourceCallSite {
            call_kind: "read-file-sync".to_string(),
            line,
        }],
    }
}

#[test]
fn json_graph_keeps_and_merges_resource_provenance() {
    let reason = |line| {
        ImpactReason::new(
            "db/schema.sql".to_string(),
            vec![
                "db/schema.sql".to_string(),
                "src/load-schema.ts".to_string(),
                "tests/schema.test.ts".to_string(),
            ],
            vec!["resource".to_string(), "dependency".to_string()],
            vec![Some(resource_detail(line)), None],
        )
    };
    let plan = TestPlan {
        changed_files: Vec::new(),
        selected_tests: vec![SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: "tests/schema.test.ts".to_string(),
            confidence: Confidence::High,
            reasons: vec![reason(3), reason(7)],
            targets: Vec::new(),
        }],
        groups: Vec::new(),
        warnings: Vec::<Warning>::new(),
        fallback_triggered: false,
        fallback_reason: None,
        ..Default::default()
    };

    let graph = graph_json(&plan).unwrap();
    let resource = graph
        .edges
        .iter()
        .find(|edge| edge.via == "resource")
        .unwrap();
    let Some(ImpactEdgeDetail::Resource { call_sites, .. }) = &resource.detail else {
        panic!("resource detail must be retained");
    };
    assert_eq!(
        call_sites.iter().map(|site| site.line).collect::<Vec<_>>(),
        [3, 7]
    );
    assert!(!serde_json::to_string(&graph)
        .unwrap()
        .contains("\"detail\":null"));
}

#[test]
fn legacy_reason_omits_empty_or_none_details() {
    let reason = ImpactReason::new(
        "src/a.ts".to_string(),
        vec!["src/a.ts".to_string(), "tests/a.test.ts".to_string()],
        vec!["dependency".to_string()],
        vec![None],
    );
    let value = serde_json::to_value(reason).unwrap();
    assert!(value.get("via_details").is_none());
}

#[test]
fn resource_call_sites_merge_by_line_then_kind() {
    let mut sites = vec![
        ResourceCallSite {
            call_kind: "read-file-sync".to_string(),
            line: 9,
        },
        ResourceCallSite {
            call_kind: "glob".to_string(),
            line: 3,
        },
    ];
    merge_call_sites(
        &mut sites,
        &[
            ResourceCallSite {
                call_kind: "read-file".to_string(),
                line: 3,
            },
            ResourceCallSite {
                call_kind: "glob".to_string(),
                line: 3,
            },
        ],
    );
    assert_eq!(
        sites
            .iter()
            .map(|site| (site.line, site.call_kind.as_str()))
            .collect::<Vec<_>>(),
        [(3, "glob"), (3, "read-file"), (9, "read-file-sync")]
    );
}

#[derive(clap::Parser)]
struct PlanCli {
    #[command(flatten)]
    args: no_mistakes_core::tests::PlanArgs,
}

#[derive(clap::Parser)]
struct ImpactCli {
    #[command(flatten)]
    args: no_mistakes_core::tests::ImpactArgs,
}

/// The tests behind an unread page carry the page in their reason. It is drawn
/// as changed only when the page itself was changed or queried.
#[test]
fn an_unread_page_is_drawn_as_changed_only_when_it_changed() {
    use clap::Parser;
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/markdown-unread/fixture"),
    );
    let root = root.to_str().unwrap();
    for (changed, page_type) in [
        ("docs/setup.md", "intermediate"),
        ("docs/broken.md", "changed"),
    ] {
        let plan = PlanCli::parse_from(["plan", "--root", root, "--changed-file", changed]);
        let plan = no_mistakes_core::tests::plan::detailed_plan(&plan.args).unwrap();
        let impact = ImpactCli::parse_from(["impact", "--root", root, changed]);
        let impact = no_mistakes_core::tests::impact::generate_impact_plan(&impact.args).unwrap();
        for plan in [plan, impact] {
            let graph = graph_json(&plan).unwrap();
            let page = graph
                .nodes
                .iter()
                .find(|node| node.name == "docs/broken.md")
                .unwrap();
            assert_eq!(page.r#type, page_type, "{changed}: {plan:#?}");
            assert_eq!(
                graph_mermaid(&plan)
                    .unwrap()
                    .contains("docs/broken.md\"]:::changed"),
                page_type == "changed",
                "{changed}: {plan:#?}"
            );
        }
    }
}
