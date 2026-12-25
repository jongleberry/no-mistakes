use super::{duplicate_selectors, Certainty, ExactSelector, Origin, UniqueSelectorPolicy};
use std::path::Path;

fn selector<'a>(file: &'a str, attribute: &'a str, line: usize) -> ExactSelector<'a> {
    ExactSelector {
        file: Path::new(file),
        attribute,
        value: "save",
        line,
        recovered: false,
        origin: None,
        certainty: Default::default(),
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
            .definite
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
    let duplicates = duplicate_selectors(selectors, policy, report_path).definite;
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
            duplicate_selectors(selectors, policy, report_path)
                .definite
                .len(),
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
            duplicate_selectors(selectors, policy, report_path)
                .definite
                .len(),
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
        let duplicates = duplicate_selectors(selectors, policy, report_path).definite;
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
    assert!(duplicate_selectors(selectors, policy, report_path)
        .definite
        .is_empty());
}

#[test]
fn only_a_proven_repeat_is_definite() {
    let origin = |site: &str| Origin {
        source: "helper".to_owned(),
        site: site.to_owned(),
    };
    let (first, second) = (origin("first"), origin("second"));
    let call = |line, origin, certainty| ExactSelector {
        recovered: true,
        origin: Some(origin),
        certainty,
        ..selector("a.tsx", "data-testid", line)
    };
    let literal = || selector("b.tsx", "data-testid", 9);
    let (one_of, partial) = (Certainty::OneOf, Certainty::Partial);
    let cases: [(Vec<ExactSelector<'_>>, &[usize], &[usize]); 6] = [
        // One result on two elements is the same string, whichever it is.
        (
            vec![call(1, &first, one_of), call(2, &first, one_of)],
            &[1, 2],
            &[],
        ),
        (
            vec![call(1, &first, partial), call(2, &first, partial)],
            &[],
            &[1, 2],
        ),
        // Two calls of one helper say nothing about each other.
        (
            vec![call(1, &first, one_of), call(2, &second, one_of)],
            &[],
            &[],
        ),
        // The literal is not reported: the call is what cannot be judged.
        (vec![call(1, &first, one_of), literal()], &[], &[1]),
        (vec![call(1, &first, partial), literal()], &[], &[1]),
        (
            vec![call(1, &first, one_of), literal(), literal()],
            &[9, 9],
            &[1],
        ),
    ];
    for (selectors, definite, possible) in cases {
        let policy = UniqueSelectorPolicy {
            test_ids: true,
            ..Default::default()
        };
        let found = duplicate_selectors(selectors, policy, report_path);
        let lines = |found: Vec<super::DuplicateSelector>| -> Vec<usize> {
            found.iter().map(|one| one.line).collect()
        };
        assert_eq!(lines(found.definite), definite);
        assert_eq!(lines(found.possible), possible);
    }
}
