use super::render_json_comment;
use no_mistakes_core::tests::plan::size::{ReportSizeLimit, ReportSizePolicy};
use no_mistakes_core::tests::{Confidence, ImpactReason, SelectedTest, TestPlan};

fn detailed_plan(rows: usize, width: usize) -> TestPlan {
    TestPlan {
        selected_tests: (0..rows)
            .map(|row| {
                let long = "x".repeat(width);
                SelectedTest {
                    test_file: format!("test-{row}-{long}.test.ts"),
                    kind: None,
                    native_scope: Default::default(),
                    confidence: Confidence::High,
                    reasons: vec![ImpactReason::new(
                        format!("changed-{row}-{long}.ts"),
                        vec![
                            format!("changed-{row}-{long}.ts"),
                            format!("middle-{row}-{long}.ts"),
                            format!("test-{row}-{long}.test.ts"),
                        ],
                        vec!["import".to_string(), "import".to_string()],
                        vec![None, None],
                    )],
                    targets: vec![],
                }
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn json_comment_rendering_does_not_allocate_the_oversized_comment() {
    let mut plan = detailed_plan(64, 1024);
    let full_comment = no_mistakes_core::tests::comment_render::render_markdown_plan(&plan);
    assert!(full_comment.len() > 100_000);
    let limit = ReportSizeLimit(4096);
    let (result, bytes) = crate::allocations::observe_bytes(|| {
        render_json_comment(limit, &mut plan, false, false, Default::default())
    });
    result.unwrap();
    let comment = plan.comment.as_deref().unwrap();
    assert!(
        comment.contains("exceeding the report size limit"),
        "{comment}"
    );
    assert!(
        bytes < full_comment.len() / 2,
        "allocated {bytes} bytes for a {} byte comment",
        full_comment.len()
    );
}

#[test]
fn json_comment_rendering_preserves_the_complete_comment_when_it_fits() {
    let mut plan = detailed_plan(2, 8);
    let expected = no_mistakes_core::tests::comment_render::render_markdown_plan(&plan);
    let policy = ReportSizePolicy::node(ReportSizeLimit(usize::MAX));
    render_json_comment(
        policy.limit,
        &mut plan,
        policy.json_newline,
        false,
        Default::default(),
    )
    .unwrap();
    assert_eq!(plan.comment.as_deref(), Some(expected.as_str()));
}

#[test]
fn json_comment_rendering_honors_full_warning_files() {
    let mut plan = TestPlan {
        unaccounted_changed_files: (1..=7).map(|i| format!("input-{i}.txt")).collect(),
        ..Default::default()
    };
    let limit = ReportSizeLimit(8192);
    render_json_comment(limit, &mut plan, false, false, Default::default()).unwrap();
    assert!(plan.comment.take().unwrap().contains("and 2 more"));
    render_json_comment(
        limit,
        &mut plan,
        false,
        false,
        no_mistakes_core::tests::WarningFiles::All,
    )
    .unwrap();
    assert!(plan.comment.unwrap().contains("input-6.txt, input-7.txt"));
}
