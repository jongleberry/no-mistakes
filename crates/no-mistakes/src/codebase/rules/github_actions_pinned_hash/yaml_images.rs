use super::RULE_ID;
use crate::codebase::yaml_document::{Document, Kind};
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::finding::RuleFinding;

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;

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
        remaining: 0,
        limited: false,
    };
    let mut expansion_remaining = ALIAS_EXPANSION_ALLOWANCE;
    for (index, &root) in document.roots().iter().enumerate().skip(start_root) {
        let end = document
            .roots()
            .get(index + 1)
            .copied()
            .unwrap_or(document.nodes.len());
        walker.remaining = end
            .saturating_sub(root)
            .saturating_mul(4)
            .saturating_add(expansion_remaining);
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
    remaining: usize,
    limited: bool,
}

impl ImageWalker<'_> {
    fn inspect_root(&mut self, root: usize) {
        if let Some(jobs) = self
            .document
            .field(root, "jobs")
            .and_then(|id| self.document.mapping(id))
        {
            for job in jobs.as_chunks::<2>().0 {
                self.inspect_job(job[1]);
            }
        } else if let Some(steps) = self.document.sequence(root) {
            self.inspect_steps(steps, None);
        } else if let Some(steps) = self
            .document
            .field(root, "runs")
            .and_then(|runs| self.document.field(runs, "steps"))
            .and_then(|steps| self.document.sequence(steps))
        {
            self.inspect_steps(steps, None);
        }
    }

    fn inspect_job(&mut self, job: usize) {
        if self.document.mapping(job).is_none() {
            return;
        }
        self.inspect_docker_use(job, None);
        if let Some(container) = self.document.field(job, "container") {
            if self.document.mapping(container).is_some() {
                self.inspect_field(container, "image");
            } else {
                self.inspect_field(job, "container");
            }
        }
        if let Some(services) = self
            .document
            .field(job, "services")
            .and_then(|id| self.document.mapping(id))
        {
            for service in services.as_chunks::<2>().0 {
                self.inspect_field(service[1], "image");
            }
        }
        if let Some(steps) = self
            .document
            .field(job, "steps")
            .and_then(|id| self.document.sequence(id))
        {
            self.inspect_steps(steps, None);
        }
    }

    fn inspect_steps(&mut self, steps: &[usize], alias_line: Option<usize>) {
        if self.remaining == 0 || self.active.len() == 256 {
            self.limited = true;
            return;
        }
        let Some(remaining) = self.remaining.checked_sub(steps.len() + 1) else {
            self.remaining = 0;
            self.limited = true;
            return;
        };
        self.remaining = remaining;
        let doc = self.document;
        for &step in steps {
            let step_alias = alias_line.or_else(|| doc.is_alias(step).then(|| doc.nodes[step].line));
            self.inspect_docker_use(step, step_alias);
            let Some(parallel_id) = doc.field(step, "parallel") else {
                continue;
            };
            let resolved = doc.resolved_id(parallel_id);
            if !self.active.insert(resolved) {
                continue;
            }
            if let Some(parallel_steps) = doc.sequence(parallel_id) {
                let parallel_alias =
                    step_alias.or_else(|| doc.is_alias(parallel_id).then(|| doc.nodes[parallel_id].line));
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
        if let Some(image) = doc
            .field(parent, "uses")
            .and_then(|v| doc.scalar(v))
            .and_then(|uses| uses.trim().strip_prefix("docker://"))
        {
            self.report(parent, "uses", image, alias_line);
        }
    }

    fn inspect_field(&mut self, parent: usize, key: &str) {
        let doc = self.document;
        if let Some(image) = doc.field(parent, key).and_then(|v| doc.scalar(v)) {
            self.report(parent, key, image, None);
        }
    }

    fn report(&mut self, parent: usize, key: &str, image: &str, alias_line: Option<usize>) {
        let image = image.trim();
        let expression = image.contains("${{");
        if !expression && pinned(image) {
            return;
        }
        let line = alias_line.unwrap_or_else(|| match self.document.nodes[parent].kind {
            Kind::Alias(_) => self.document.nodes[parent].line,
            _ => self.document.field_line(parent, key).unwrap_or(self.document.nodes[parent].line),
        });
        let message = if expression {
            format!("{}:{line}: `{key}` image is an expression; cannot verify its digest", self.file)
        } else {
            format!("{}:{line}: `{key}` image `{image}` must be pinned with `@sha256:<64-hex-digest>`; resolve and pin the image digest", self.file)
        };
        self.push_finding(line, message, expression.then(|| "unanalyzable".to_owned()));
    }

    fn push_finding(&mut self, line: usize, message: String, target: Option<String>) {
        self.findings.push(RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_owned(),
            file: self.file.to_owned(),
            line,
            message,
            import: None,
            target,
        });
    }
}

fn pinned(image: &str) -> bool {
    image
        .rsplit_once("@sha256:")
        .is_some_and(|(name, digest)| {
            !name.is_empty() && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
        })
}
