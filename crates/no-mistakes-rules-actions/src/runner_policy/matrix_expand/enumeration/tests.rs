use super::{static_exclusions, BaseRows, ComparisonBudget, Row, RowBudget, Traversal};
use serde_yaml::Value;
use std::{collections::BTreeMap, sync::Arc};

#[test]
fn comparison_work_is_charged_before_parsing_and_visiting_exclusions() {
    let key: Arc<str> = Arc::from("axis");
    let exclusion: Value = serde_yaml::from_str("[{axis: a}]").unwrap();
    let readiness = BTreeMap::from([(Arc::clone(&key), 1)]);
    let mut budget = RowBudget(usize::MAX);
    let mut no_work = 0;
    let reason = static_exclusions(Some(&exclusion), &readiness, &mut no_work, &mut budget)
        .err()
        .unwrap();
    assert!(reason.contains("work limit"));

    let mut work = 1;
    let exclusions =
        static_exclusions(Some(&exclusion), &readiness, &mut work, &mut budget).unwrap();
    let choices = [Value::from("a")];
    let mut comparisons = ComparisonBudget::default();
    let mut traversal = Traversal {
        axes: vec![(key, &choices)],
        exclusions,
        work: 2,
        base: BaseRows::default(),
        comparisons: &mut comparisons,
        budget: &mut budget,
    };
    traversal.collect(0, 0, None, &mut Row::new()).unwrap();
    assert!(traversal.base.limit_exhausted);
    let reason = traversal.base.definite.reason.as_deref().unwrap();
    assert!(reason.contains("work limit"));
    assert!(traversal.base.definite.rows.is_empty());
}
