use crate::codebase::yaml_document::{Document, Kind};
use crate::fx::FxHashSet;

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;
pub(in crate::codebase::rules) const MAX_ALIAS_FINDING_BYTES: usize = 1024 * 1024;

pub(in crate::codebase::rules) struct YamlImageRef<'a> {
    pub(in crate::codebase::rules) root_index: usize,
    pub(in crate::codebase::rules) resolved_id: usize,
    pub(in crate::codebase::rules) line: usize,
    pub(in crate::codebase::rules) key: &'static str,
    pub(in crate::codebase::rules) image: &'a str,
    pub(in crate::codebase::rules) aliased: bool,
}

pub(in crate::codebase::rules) enum YamlImageEvent<'a> {
    Image(YamlImageRef<'a>),
    Limited { root_line: usize },
}

pub(in crate::codebase::rules) enum ImageVisit {
    Continue,
    Limited,
}

pub(in crate::codebase::rules) fn is_sha256_pinned(image: &str) -> bool {
    image.rsplit_once("@sha256:").is_some_and(|(name, digest)| {
        !name.is_empty() && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

pub(in crate::codebase::rules) fn visit_images_from_root<F>(
    document: &Document,
    start_root: usize,
    mut on_event: F,
) where
    F: FnMut(YamlImageEvent<'_>) -> ImageVisit,
{
    let mut walker = ImageWalker {
        document,
        on_event: &mut on_event,
        active: FxHashSet::default(),
        root_index: 0,
        remaining: 0,
        limited: false,
    };
    let mut expansion_remaining = ALIAS_EXPANSION_ALLOWANCE;
    for (index, &root) in document.roots().iter().enumerate().skip(start_root) {
        let end = document.roots().get(index + 1).copied().unwrap_or(document.nodes.len());
        walker.root_index = index;
        walker.remaining = end.saturating_sub(root).saturating_mul(4).saturating_add(expansion_remaining);
        walker.limited = false;
        walker.inspect_root(root);
        expansion_remaining = expansion_remaining.min(walker.remaining);
        if walker.limited {
            let root_line = document.nodes[root].line;
            let _ = (walker.on_event)(YamlImageEvent::Limited { root_line });
        }
    }
}

struct ImageWalker<'a, F> {
    document: &'a Document,
    on_event: &'a mut F,
    active: FxHashSet<usize>,
    root_index: usize,
    remaining: usize,
    limited: bool,
}

fn alias_line_of(doc: &Document, id: usize, parent: Option<usize>) -> Option<usize> {
    parent.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line))
}

impl<F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'_, F> {
    fn inspect_root(&mut self, root: usize) {
        let doc = self.document;
        if let Some(jobs_id) = doc.field(root, "jobs") {
            let jobs_alias = alias_line_of(doc, jobs_id, None);
            for job in doc.mapping(jobs_id).into_iter().flat_map(|m| m.as_chunks::<2>().0) {
                self.inspect_job(job[1], alias_line_of(doc, job[1], jobs_alias));
            }
        } else if let Some(steps) = doc.sequence(root) {
            self.inspect_steps(steps, None);
        } else if let Some(runs_id) = doc.field(root, "runs") {
            let runs_alias = alias_line_of(doc, runs_id, None);
            if let Some(steps_id) = doc.field(runs_id, "steps") {
                if let Some(steps) = doc.sequence(steps_id) {
                    self.inspect_steps(steps, alias_line_of(doc, steps_id, runs_alias));
                }
            }
        }
    }

    fn inspect_job(&mut self, job: usize, alias_line: Option<usize>) {
        let doc = self.document;
        if self.limited || doc.mapping(job).is_none() {
            return;
        }
        self.inspect_docker_use(job, alias_line);
        if let Some(container) = doc.field(job, "container") {
            if doc.mapping(container).is_some() {
                self.inspect_field(container, "image", alias_line_of(doc, container, alias_line), false);
            } else {
                self.inspect_field(job, "container", alias_line, false);
            }
        }
        if let Some(services_id) = doc.field(job, "services") {
            let services_alias = alias_line_of(doc, services_id, alias_line);
            for svc in doc.mapping(services_id).into_iter().flat_map(|m| m.as_chunks::<2>().0) {
                self.inspect_field(svc[1], "image", alias_line_of(doc, svc[1], services_alias), true);
            }
        }
        if let Some(steps_id) = doc.field(job, "steps") {
            if let Some(steps) = doc.sequence(steps_id) {
                self.inspect_steps(steps, alias_line_of(doc, steps_id, alias_line));
            }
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
        if self.limited || self.active.len() == 256 || !self.charge(steps.len() + 1) {
            self.limited = true;
            return;
        }
        let doc = self.document;
        for &step in steps {
            if self.limited || !self.charge(doc.mapping(step).map_or(1, |m| m.len() / 2 + 1)) {
                return;
            }
            let step_alias = alias_line_of(doc, step, alias_line);
            self.inspect_docker_use(step, step_alias);
            let Some(parallel_id) = (!self.limited).then(|| doc.field(step, "parallel")).flatten()
            else {
                continue;
            };
            let resolved = doc.resolved_id(parallel_id);
            if !self.active.insert(resolved) {
                continue;
            }
            if let Some(parallel_steps) = doc.sequence(parallel_id) {
                self.inspect_steps(parallel_steps, alias_line_of(doc, parallel_id, step_alias));
            }
            self.active.remove(&resolved);
        }
    }

    fn inspect_docker_use(&mut self, parent: usize, alias_line: Option<usize>) {
        if let Some(val) = self.document.field(parent, "uses") {
            if let Some(img) = self.document.scalar(val).and_then(|u| u.trim().strip_prefix("docker://")) {
                self.emit(parent, val, "uses", img, alias_line);
            }
        }
    }

    fn inspect_field(&mut self, parent: usize, key: &'static str, alias_line: Option<usize>, skip_empty: bool) {
        if let Some(val) = self.document.field(parent, key) {
            if let Some(image) = self.document.scalar(val) {
                if skip_empty && image.is_empty() {
                    return;
                }
                let trimmed = image.trim();
                let normalized = trimmed.strip_prefix("docker://").unwrap_or(trimmed);
                self.emit(parent, val, key, normalized, alias_line);
            }
        }
    }

    fn emit(&mut self, parent: usize, val: usize, key: &'static str, image: &str, alias_line: Option<usize>) {
        if self.limited {
            return;
        }
        let doc = self.document;
        let line = alias_line.unwrap_or_else(|| match doc.nodes[parent].kind {
            Kind::Alias(_) => doc.nodes[parent].line,
            _ => doc.field_line(parent, key).unwrap_or(doc.nodes[parent].line),
        });
        let item = YamlImageRef {
            root_index: self.root_index,
            resolved_id: doc.resolved_id(val),
            line,
            key,
            image: image.trim(),
            aliased: alias_line.is_some() || doc.is_alias(val) || doc.is_alias(parent),
        };
        self.limited = matches!((self.on_event)(YamlImageEvent::Image(item)), ImageVisit::Limited);
    }
}
