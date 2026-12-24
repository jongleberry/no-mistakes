use super::{duplicate_selectors, ExactSelector, UniqueSelectorPolicy};
use std::path::Path;

fn selector<'a>(file: &'a str, attribute: &'a str, line: usize) -> ExactSelector<'a> {
    ExactSelector {
        file: Path::new(file),
        attribute,
        value: "save",
        line,
        recovered: false,
        origin: None,
    }
}

#[test]
fn two_evaluations_of_one_source_do_not_collide() {
    let origin = |source: &str, site: &str| super::Origin {
        source: source.into(),
        site: site.into(),
    };
    let (first, second, other) = (origin("a", "1"), origin("a", "2"), origin("b", "1"));
    let lines = |origins: &[Option<&super::Origin>]| {
        let selectors: Vec<_> = origins
            .iter()
            .enumerate()
            .map(|(line, origin)| ExactSelector {
                origin: *origin,
                ..selector("a.tsx", "data-testid", line)
            })
            .collect();
        let policy = UniqueSelectorPolicy {
            test_ids: true,
            ..Default::default()
        };
        duplicate_selectors(selectors, policy, report_path)
            .iter()
            .map(|hit| hit.line)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&[Some(&first), Some(&second)]), [0usize; 0]);
    assert_eq!(lines(&[Some(&first), Some(&second), Some(&first)]), [0, 2]);
    assert_eq!(lines(&[Some(&first), None]), [0, 1]);
    assert_eq!(lines(&[Some(&first), Some(&other)]), [0, 1]);
}

fn report_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn duplicates_preserve_occurrences_and_sort_by_value_file_line_and_attribute() {
    let selectors = [
        selector("b.tsx", "data-testid", 2),
        selector("b.tsx", "data-pw", 2),
        selector("b.tsx", "data-pw", 2),
        selector("b.tsx", "data-pw", 1),
        selector("a.tsx", "data-pw", 4),
        ExactSelector {
            value: "close",
            ..selector("c.tsx", "data-pw", 1)
        },
        ExactSelector {
            value: "close",
            ..selector("d.tsx", "data-pw", 1)
        },
        ExactSelector {
            value: "unique",
            ..selector("e.tsx", "data-pw", 1)
        },
    ];
    let policy = UniqueSelectorPolicy {
        test_ids: true,
        ..Default::default()
    };
    let duplicates = duplicate_selectors(selectors, policy, report_path);
    let rows: Vec<_> = duplicates
        .iter()
        .map(|hit| {
            (
                hit.value.as_str(),
                hit.file.as_str(),
                hit.line,
                hit.attribute.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("close", "c.tsx", 1, "data-pw"),
            ("close", "d.tsx", 1, "data-pw"),
            ("save", "a.tsx", 4, "data-pw"),
            ("save", "b.tsx", 1, "data-pw"),
            ("save", "b.tsx", 2, "data-pw"),
            ("save", "b.tsx", 2, "data-pw"),
            ("save", "b.tsx", 2, "data-testid"),
        ]
    );
}

#[test]
fn html_and_test_ids_share_a_group_in_aggregate_mode() {
    for (aggregate, count) in [(false, 0), (true, 2)] {
        let selectors = [
            selector("a.tsx", "data-testid", 1),
            selector("b.tsx", "id", 1),
        ];
        let policy = UniqueSelectorPolicy {
            test_ids: true,
            html_ids: true,
            aggregate,
            ..Default::default()
        };
        assert_eq!(
            duplicate_selectors(selectors, policy, report_path).len(),
            count
        );
    }
}

#[test]
fn test_id_policy_only_includes_html_ids_when_configured() {
    for (configured_html_id_selector, count) in [(false, 0), (true, 2)] {
        let selectors = [selector("a.tsx", "id", 1), selector("b.tsx", "id", 1)];
        let policy = UniqueSelectorPolicy {
            test_ids: true,
            configured_html_id_selector,
            ..Default::default()
        };
        assert_eq!(
            duplicate_selectors(selectors, policy, report_path).len(),
            count
        );
    }
}

#[test]
fn html_and_test_id_literal_policies_are_independent() {
    for (literal_html_ids_only, literal_test_ids_only, expected) in [
        (
            false,
            false,
            ["data-testid", "id", "data-testid", "id"].as_slice(),
        ),
        (true, false, ["data-testid", "data-testid"].as_slice()),
        (false, true, ["id", "id"].as_slice()),
        (true, true, [].as_slice()),
    ] {
        let selectors = [
            selector("a.tsx", "data-testid", 3),
            selector("a.tsx", "id", 3),
            ExactSelector {
                recovered: true,
                ..selector("b.tsx", "data-testid", 8)
            },
            ExactSelector {
                recovered: true,
                ..selector("b.tsx", "id", 8)
            },
        ];
        let policy = UniqueSelectorPolicy {
            test_ids: true,
            html_ids: true,
            literal_html_ids_only,
            literal_test_ids_only,
            ..Default::default()
        };
        let duplicates = duplicate_selectors(selectors, policy, report_path);
        let attributes: Vec<_> = duplicates
            .iter()
            .map(|hit| hit.attribute.as_str())
            .collect();
        assert_eq!(attributes, expected);
    }
}

#[test]
fn html_only_policy_excludes_test_ids() {
    let selectors = [
        selector("a.tsx", "data-testid", 1),
        selector("b.tsx", "data-testid", 1),
    ];
    let policy = UniqueSelectorPolicy {
        html_ids: true,
        ..Default::default()
    };
    assert!(duplicate_selectors(selectors, policy, report_path).is_empty());
}
