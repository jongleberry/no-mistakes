use super::retain_findings;
use crate::graph_model::CheckFinding;
use crate::{QueueSide, TestScopeMatcher};
use std::path::Path;

/// `in.ts` takes part on `only`, `out.ts` on neither side.
struct OneSide {
    only: QueueSide,
    off: Option<QueueSide>,
}

impl TestScopeMatcher for OneSide {
    fn is_match(&self, _root: &Path, _path: &Path) -> bool {
        false
    }

    fn in_queue_scope(&self, side: QueueSide, file: &str) -> bool {
        side == self.only && file == "in.ts"
    }

    fn queue_side_off(&self, side: QueueSide) -> bool {
        self.off == Some(side)
    }
}

const PRODUCER: [&str; 9] = [
    "unmatched-producer",
    "invalid-job-id",
    "debounce-ttl",
    "scheduler-template-option",
    "missing-job-option",
    "unbounded-job-retention",
    "mixed-priority",
    "job-state-as-record",
    "single-flight-ordering",
];
/// The producer kinds that `check` also reports without any globs.
const POLICIES: [&str; 4] = [
    "missing-job-option",
    "unbounded-job-retention",
    "job-state-as-record",
    "single-flight-ordering",
];
const WORKER: [&str; 5] = [
    "unmatched-worker",
    "unmatched-worker-unresolved-producers",
    "shared-queue-rate-limit",
    "worker-rate-limit-per-process",
    "self-dedup-enqueue",
];
/// Scoped elsewhere or by another setting.
const OTHER: [&str; 4] = [
    "queue-cycle",
    "enqueue-and-wait",
    "enqueue-and-wait-declaration",
    "empty-glob",
];

fn finding(kind: &str, file: &str, line: usize) -> CheckFinding {
    CheckFinding {
        kind: kind.to_string(),
        file: file.to_string(),
        line,
        queue_file: None,
        queue_name: None,
        job: None,
        message: String::new(),
        severity: None,
    }
}

fn kept(scope: &OneSide, file: &str, line: usize) -> Vec<String> {
    let mut findings = [&PRODUCER[..], &WORKER[..], &OTHER[..]]
        .concat()
        .into_iter()
        .map(|kind| finding(kind, file, line))
        .collect();
    retain_findings(&mut findings, scope);
    findings.into_iter().map(|finding| finding.kind).collect()
}

#[test]
fn each_finding_kind_follows_its_side() {
    let producers = OneSide {
        only: QueueSide::Enqueues,
        off: None,
    };
    let workers = OneSide {
        only: QueueSide::Workers,
        off: None,
    };
    assert_eq!(
        kept(&producers, "in.ts", 1),
        [&PRODUCER[..], &OTHER[..]].concat()
    );
    assert_eq!(
        kept(&workers, "in.ts", 1),
        [&WORKER[..], &OTHER[..]].concat()
    );
    assert_eq!(kept(&producers, "out.ts", 1), OTHER);
    // Language findings report line 0 and keep their own globs.
    assert_eq!(kept(&producers, "out.ts", 0).len(), 18);
}

#[test]
fn a_side_that_is_off_leaves_the_other_side_unreported_as_unmatched() {
    let workers_off = OneSide {
        only: QueueSide::Enqueues,
        off: Some(QueueSide::Workers),
    };
    assert!(!kept(&workers_off, "in.ts", 1).contains(&"unmatched-producer".to_string()));
    let enqueues_off = OneSide {
        only: QueueSide::Workers,
        off: Some(QueueSide::Enqueues),
    };
    // A policy with its own key runs without globs, so an empty list leaves it on.
    assert_eq!(
        kept(&enqueues_off, "out.ts", 1),
        [&POLICIES[..], &OTHER[..]].concat()
    );
    assert_eq!(
        kept(&enqueues_off, "in.ts", 1),
        [&POLICIES[..], &WORKER[2..], &OTHER[..]].concat()
    );
}
