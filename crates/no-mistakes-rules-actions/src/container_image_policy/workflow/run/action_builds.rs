//! Local tags written by `docker/build-push-action` steps.

use crate::docker_build_secrets::secret_expr::expr_close;
use crate::yaml_document::Document;

pub(super) struct ActionBuild {
    pub(super) root: usize,
    pub(super) job: String,
    pub(super) job_node: Option<usize>,
    pub(super) step_node: usize,
    pub(super) step: usize,
    pub(super) tags: Vec<String>,
}

pub(super) fn collect(document: &Document, start_root: usize) -> Vec<ActionBuild> {
    let mut builds = Vec::new();
    for &root in document.roots().iter().skip(start_root) {
        if let Some(runs) = document.field(root, "runs") {
            scan_steps(document, runs, root, String::new(), None, &mut builds);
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
                &mut builds,
            );
        }
    }
    builds
}

fn scan_steps(
    document: &Document,
    owner: usize,
    root: usize,
    job: String,
    job_node: Option<usize>,
    builds: &mut Vec<ActionBuild>,
) {
    let steps = document
        .field(owner, "steps")
        .and_then(|id| document.sequence(id));
    for (index, &step) in steps.unwrap_or_default().iter().enumerate() {
        if !is_build_push(document, step) || !loads(document, step) {
            continue;
        }
        let tags = document
            .field(step, "with")
            .and_then(|with| document.field(with, "tags"))
            .and_then(|tags| document.scalar(tags))
            .map(split_tags)
            .unwrap_or_default();
        builds.push(ActionBuild {
            root,
            job: job.clone(),
            job_node,
            step_node: step,
            step: index,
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

fn split_tags(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut tags = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"${{") {
            if let Some(close) = expr_close(&text[index + 3..]) {
                index += 3 + close + 2;
                continue;
            }
        }
        if matches!(bytes[index], b',' | b'\n' | b'\r') {
            push_tag(&text[start..index], &mut tags);
            start = index + 1;
        }
        index += 1;
    }
    push_tag(&text[start..], &mut tags);
    tags
}

fn push_tag(tag: &str, tags: &mut Vec<String>) {
    let tag = tag.trim();
    if !tag.is_empty() {
        tags.push(tag.to_owned());
    }
}

fn key_name(document: &Document, key: usize) -> String {
    document
        .scalar_or_primitive(key)
        .unwrap_or_default()
        .to_owned()
}
