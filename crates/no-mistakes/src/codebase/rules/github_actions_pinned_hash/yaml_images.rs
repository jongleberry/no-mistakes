use super::RULE_ID;
use crate::codebase::yaml_document::{Document, Kind};
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn append_images(document: &Document, file: &str, findings: &mut Vec<RuleFinding>) {
    append_images_from_root(document, 0, file, findings);
}

pub(super) fn append_images_from_root(
    document: &Document,
    start_root: usize,
    file: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let mut active = FxHashSet::default();
    for &root in document.roots().iter().skip(start_root) {
        if let Some(jobs) = document
            .field(root, "jobs")
            .and_then(|id| document.mapping(id))
        {
            for job in jobs.as_chunks::<2>().0 {
                inspect_job(document, job[1], file, findings, &mut active);
            }
        } else if let Some(steps) = document.sequence(root) {
            inspect_steps(document, steps, file, findings, &mut active, None);
        } else if let Some(steps) = document
            .field(root, "runs")
            .and_then(|runs| document.field(runs, "steps"))
            .and_then(|steps| document.sequence(steps))
        {
            inspect_steps(document, steps, file, findings, &mut active, None);
        }
    }
}

fn inspect_job(
    document: &Document,
    job: usize,
    file: &str,
    findings: &mut Vec<RuleFinding>,
    active: &mut FxHashSet<usize>,
) {
    if document.mapping(job).is_none() {
        return;
    }
    inspect_docker_use(document, job, file, findings, None);
    if let Some(container) = document.field(job, "container") {
        if document.mapping(container).is_some() {
            inspect_field(document, container, "image", file, findings);
        } else {
            inspect_field(document, job, "container", file, findings);
        }
    }
    if let Some(services) = document
        .field(job, "services")
        .and_then(|id| document.mapping(id))
    {
        for service in services.as_chunks::<2>().0 {
            inspect_field(document, service[1], "image", file, findings);
        }
    }
    if let Some(steps) = document
        .field(job, "steps")
        .and_then(|id| document.sequence(id))
    {
        inspect_steps(document, steps, file, findings, active, None);
    }
}

fn inspect_steps(
    document: &Document,
    steps: &[usize],
    file: &str,
    findings: &mut Vec<RuleFinding>,
    active: &mut FxHashSet<usize>,
    alias_line: Option<usize>,
) {
    for &step in steps {
        let step_alias =
            alias_line.or_else(|| document.is_alias(step).then(|| document.nodes[step].line));
        inspect_docker_use(document, step, file, findings, step_alias);
        let Some(parallel_id) = document.field(step, "parallel") else {
            continue;
        };
        let resolved = document.resolved_id(parallel_id);
        if !active.insert(resolved) {
            continue;
        }
        if let Some(parallel_steps) = document.sequence(parallel_id) {
            let parallel_alias = step_alias.or_else(|| {
                document
                    .is_alias(parallel_id)
                    .then(|| document.nodes[parallel_id].line)
            });
            inspect_steps(
                document,
                parallel_steps,
                file,
                findings,
                active,
                parallel_alias,
            );
        }
        active.remove(&resolved);
    }
}

fn inspect_docker_use(
    document: &Document,
    parent: usize,
    file: &str,
    findings: &mut Vec<RuleFinding>,
    alias_line: Option<usize>,
) {
    let Some(image) = document
        .field(parent, "uses")
        .and_then(|value| document.scalar(value))
        .and_then(|uses| uses.trim().strip_prefix("docker://"))
    else {
        return;
    };
    report(document, parent, "uses", image, file, alias_line, findings);
}

fn inspect_field(
    document: &Document,
    parent: usize,
    key: &str,
    file: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let Some(value) = document.field(parent, key) else {
        return;
    };
    if let Some(image) = document.scalar(value) {
        report(document, parent, key, image, file, None, findings);
    }
}

fn report(
    document: &Document,
    parent: usize,
    key: &str,
    image: &str,
    file: &str,
    alias_line: Option<usize>,
    findings: &mut Vec<RuleFinding>,
) {
    let image = image.trim();
    let expression = image.contains("${{");
    if !expression && pinned(image) {
        return;
    }
    let line = if let Some(line) = alias_line {
        line
    } else if matches!(document.nodes[parent].kind, Kind::Alias(_)) {
        document.nodes[parent].line
    } else {
        document
            .field_line(parent, key)
            .unwrap_or(document.nodes[parent].line)
    };
    findings.push(RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: if expression {
            format!("{file}:{line}: `{key}` image is an expression; cannot verify its digest")
        } else {
            format!(
                "{file}:{line}: `{key}` image `{image}` must be pinned with `@sha256:<64-hex-digest>`; resolve and pin the image digest"
            )
        },
        import: None,
        target: expression.then(|| "unanalyzable".to_owned()),
    });
}

fn pinned(image: &str) -> bool {
    let Some((name, digest)) = image.rsplit_once("@sha256:") else {
        return false;
    };
    !name.is_empty() && digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}
