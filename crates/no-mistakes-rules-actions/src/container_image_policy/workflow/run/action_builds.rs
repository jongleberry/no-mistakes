//! Local tags written by `docker/build-push-action` steps.

use crate::yaml_document::Document;
use crate::yaml_traversal::AliasTraversal as Traversal;

mod tags;

use tags::split_tags;

pub(super) struct ActionBuild {
    pub(super) root: usize,
    pub(super) job: String,
    pub(super) job_node: Option<usize>,
    pub(super) step_node: usize,
    pub(super) step: usize,
    pub(super) parallel_group: Option<usize>,
    pub(super) parallel_definitely_runs: bool,
    pub(super) tags: Vec<String>,
}

struct Scan<'a> {
    document: &'a Document,
    root: usize,
    job: &'a str,
    job_node: Option<usize>,
}

#[derive(Clone, Copy)]
struct ParallelState {
    order: Option<usize>,
    group: Option<usize>,
    definitely_runs: bool,
}

pub(super) struct ActionBuilds {
    pub(super) builds: Vec<ActionBuild>,
    pub(super) limited: bool,
}

pub(super) fn collect(document: &Document, start_root: usize) -> ActionBuilds {
    let mut collected = ActionBuilds {
        builds: Vec::new(),
        limited: false,
    };
    let mut traversal = Traversal::new(document);
    for &root in document.roots().iter().skip(start_root) {
        if let Some(runs) = document.field(root, "runs") {
            scan_steps(
                document,
                runs,
                root,
                String::new(),
                None,
                &mut collected.builds,
                &mut traversal,
            );
        }
        let jobs = document
            .field(root, "jobs")
            .and_then(|id| document.mapping(id))
            .unwrap_or_default();
        for &[key, job] in jobs.as_chunks::<2>().0 {
            scan_steps(
                document,
                job,
                root,
                key_name(document, key),
                Some(job),
                &mut collected.builds,
                &mut traversal,
            );
        }
    }
    collected.limited = traversal.limited();
    collected
}

fn scan_steps(
    document: &Document,
    owner: usize,
    root: usize,
    job: String,
    job_node: Option<usize>,
    builds: &mut Vec<ActionBuild>,
    traversal: &mut Traversal,
) {
    let steps = document
        .field(owner, "steps")
        .and_then(|id| document.sequence(id))
        .unwrap_or_default();
    let scan = Scan {
        document,
        root,
        job: &job,
        job_node,
    };
    scan_sequence(
        &scan,
        steps,
        ParallelState {
            order: None,
            group: None,
            definitely_runs: true,
        },
        &mut Vec::new(),
        builds,
        traversal,
    );
}

fn scan_sequence(
    scan: &Scan<'_>,
    steps: &[usize],
    parallel: ParallelState,
    active: &mut Vec<usize>,
    builds: &mut Vec<ActionBuild>,
    traversal: &mut Traversal,
) {
    for (index, &step) in steps.iter().enumerate() {
        if !traversal.charge() {
            return;
        }
        let order = parallel.order.unwrap_or(index);
        if let Some(group) = scan.document.field(step, "parallel") {
            let resolved = scan.document.resolved_id(group);
            if !active.contains(&resolved) {
                if active.len() == 256 {
                    traversal.limit();
                    return;
                }
                if let Some(nested) = scan.document.sequence(group) {
                    active.push(resolved);
                    scan_sequence(
                        scan,
                        nested,
                        ParallelState {
                            order: Some(order),
                            group: parallel.group.or(Some(step)),
                            definitely_runs: parallel.definitely_runs
                                && scan.document.field(step, "if").is_none(),
                        },
                        active,
                        builds,
                        traversal,
                    );
                    active.pop();
                }
            }
        }
        if !is_build_push(scan.document, step) || !loads(scan.document, step) {
            continue;
        }
        let tags = scan
            .document
            .field(step, "with")
            .and_then(|with| scan.document.field(with, "tags"))
            .and_then(|tags| scan.document.scalar(tags))
            .map(split_tags)
            .unwrap_or_default();
        builds.push(ActionBuild {
            root: scan.root,
            job: scan.job.to_owned(),
            job_node: scan.job_node,
            step_node: step,
            step: order,
            parallel_group: parallel.group,
            parallel_definitely_runs: parallel.definitely_runs,
            tags,
        });
    }
}

fn is_build_push(document: &Document, step: usize) -> bool {
    document
        .field(step, "uses")
        .and_then(|uses| document.scalar(uses))
        .is_some_and(|uses| {
            uses.trim()
                .split_once('@')
                .is_some_and(|(action, _)| action.eq_ignore_ascii_case("docker/build-push-action"))
        })
}

fn loads(document: &Document, step: usize) -> bool {
    document
        .field(step, "with")
        .and_then(|with| document.field(with, "load"))
        .and_then(|load| document.scalar_or_primitive(load))
        .is_some_and(|load| load.trim().eq_ignore_ascii_case("true"))
}

fn key_name(document: &Document, key: usize) -> String {
    document
        .scalar_or_primitive(key)
        .unwrap_or_default()
        .to_owned()
}
