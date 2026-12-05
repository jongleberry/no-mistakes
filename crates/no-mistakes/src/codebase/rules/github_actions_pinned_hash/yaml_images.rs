use super::RULE_ID;
use crate::codebase::yaml_document::{Document, Kind};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_rule_kernel::finding::RuleFinding;

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;
const MAX_ALIAS_FINDING_BYTES: usize = 1024 * 1024;

pub(super) fn append_images(document: &Document, file: &str, findings: &mut Vec<RuleFinding>) {
    append_images_from_root(document, 0, file, findings);
}

pub(super) fn append_images_from_root(
    document: &Document,
    start_root: usize,
    file: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let mut walker = ImageWalker {
        document,
        file,
        findings,
        active: FxHashSet::default(),
        image_state: FxHashMap::default(),
        remaining: 0,
        retained_bytes: 0,
        limited: false,
    };
    let mut expansion_remaining = ALIAS_EXPANSION_ALLOWANCE;
    for (index, &root) in document.roots().iter().enumerate().skip(start_root) {
        let end = document.roots().get(index + 1).copied().unwrap_or(document.nodes.len());
        walker.remaining = end.saturating_sub(root).saturating_mul(4).saturating_add(expansion_remaining);
        walker.retained_bytes = 0;
        walker.limited = false;
        walker.inspect_root(root);
        expansion_remaining = expansion_remaining.min(walker.remaining);
        if walker.limited {
            walker.push_finding(
                document.nodes[root].line,
                "cannot verify github-actions-pinned-hash: YAML image traversal exceeded its budget; simplify nested aliases so this check can verify the file".to_owned(),
                Some("unanalyzable".to_owned()),
            );
        }
    }
}

struct ImageWalker<'a> {
    document: &'a Document,
    file: &'a str,
    findings: &'a mut Vec<RuleFinding>,
    active: FxHashSet<usize>,
    image_state: FxHashMap<usize, (bool, bool)>,
    remaining: usize,
    retained_bytes: usize,
    limited: bool,
}

impl ImageWalker<'_> {
    fn inspect_root(&mut self, root: usize) {
        let doc = self.document;
        if let Some(jobs) = doc.field(root, "jobs").and_then(|id| doc.mapping(id)) {
            for job in jobs.as_chunks::<2>().0 {
                self.inspect_job(job[1]);
            }
        } else if let Some(steps) = doc.sequence(root) {
            self.inspect_steps(steps, None);
        } else if let Some(steps) = doc
            .field(root, "runs")
            .and_then(|runs| doc.field(runs, "steps"))
            .and_then(|steps| doc.sequence(steps))
        {
            self.inspect_steps(steps, None);
        }
    }

    fn inspect_job(&mut self, job: usize) {
        let doc = self.document;
        if doc.mapping(job).is_none() {
            return;
        }
        self.inspect_docker_use(job, None);
        if let Some(container) = doc.field(job, "container") {
            if doc.mapping(container).is_some() {
                self.inspect_field(container, "image");
            } else {
                self.inspect_field(job, "container");
            }
        }
        if let Some(services) = doc.field(job, "services").and_then(|id| doc.mapping(id)) {
            for service in services.as_chunks::<2>().0 {
                self.inspect_field(service[1], "image");
            }
        }
        if let Some(steps) = doc.field(job, "steps").and_then(|id| doc.sequence(id)) {
            self.inspect_steps(steps, None);
        }
    }

    fn charge(&mut self, cost: usize) -> bool {
        let Some(remaining) = self.remaining.checked_sub(cost) else {
            self.remaining = 0;
            self.limited = true;
            return false;
        };
        self.remaining = remaining;
        true
    }

    fn inspect_steps(&mut self, steps: &[usize], alias_line: Option<usize>) {
        if self.active.len() == 256 || !self.charge(steps.len() + 1) {
            self.limited = true;
            return;
        }
        let doc = self.document;
        for &step in steps {
            if !self.charge(doc.mapping(step).map_or(1, |m| m.len() / 2 + 1)) {
                return;
            }
            let step_alias = alias_line.or_else(|| doc.is_alias(step).then(|| doc.nodes[step].line));
            self.inspect_docker_use(step, step_alias);
            if self.limited {
                return;
            }
            let Some(parallel_id) = doc.field(step, "parallel") else {
                continue;
            };
            let resolved = doc.resolved_id(parallel_id);
            if !self.active.insert(resolved) {
                continue;
            }
            if let Some(parallel_steps) = doc.sequence(parallel_id) {
                let parallel_alias = step_alias
                    .or_else(|| doc.is_alias(parallel_id).then(|| doc.nodes[parallel_id].line));
                self.inspect_steps(parallel_steps, parallel_alias);
            }
            self.active.remove(&resolved);
            if self.limited {
                return;
            }
        }
    }

    fn inspect_docker_use(&mut self, parent: usize, alias_line: Option<usize>) {
        let doc = self.document;
        let Some(val) = doc.field(parent, "uses") else { return };
        if let Some(image) = doc.scalar(val).and_then(|uses| uses.trim().strip_prefix("docker://")) {
            self.report(parent, val, "uses", image, alias_line, alias_line.is_some() || doc.is_alias(val));
        }
    }

    fn inspect_field(&mut self, parent: usize, key: &str) {
        let doc = self.document;
        let Some(val) = doc.field(parent, key) else { return };
        if let Some(image) = doc.scalar(val) {
            self.report(parent, val, key, image, None, doc.is_alias(val));
        }
    }

    fn report(&mut self, parent: usize, val: usize, key: &str, image: &str, alias_line: Option<usize>, aliased: bool) {
        let image = image.trim();
        let resolved = self.document.resolved_id(val);
        let (expression, is_pinned) = *self.image_state.entry(resolved).or_insert_with(|| {
            let expr = image.contains("${{");
            (expr, !expr && pinned(image))
        });
        if is_pinned { return }
        let line = alias_line.unwrap_or_else(|| match self.document.nodes[parent].kind {
            Kind::Alias(_) => self.document.nodes[parent].line,
            _ => self.document.field_line(parent, key).unwrap_or(self.document.nodes[parent].line),
        });
        let message = if expression {
            format!("{}:{line}: `{key}` image is an expression; cannot verify its digest", self.file)
        } else {
            format!("{}:{line}: `{key}` image `{image}` must be pinned with `@sha256:<64-hex-digest>`; resolve and pin the image digest", self.file)
        };
        if aliased || self.document.is_alias(parent) {
            let next_bytes = self.retained_bytes.saturating_add(message.len());
            if next_bytes > MAX_ALIAS_FINDING_BYTES {
                self.limited = true;
                return;
            }
            self.retained_bytes = next_bytes;
        }
        self.push_finding(line, message, expression.then(|| "unanalyzable".to_owned()));
    }

    fn push_finding(&mut self, line: usize, message: String, target: Option<String>) {
        self.findings.push(RuleFinding {
            causes: Vec::new(), rule: RULE_ID.to_owned(), file: self.file.to_owned(),
            line, message, import: None, target, uncovered_lines: Vec::new()
        });
    }
}

fn pinned(image: &str) -> bool {
    image.rsplit_once("@sha256:").is_some_and(|(name, digest)| {
        !name.is_empty() && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
