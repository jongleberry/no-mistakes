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
        let end = document
            .roots()
            .get(index + 1)
            .copied()
            .unwrap_or(document.nodes.len());
        walker.root_index = index;
        walker.remaining = end
            .saturating_sub(root)
            .saturating_mul(4)
            .saturating_add(expansion_remaining);
        walker.limited = false;
        walker.inspect_root(root);
        expansion_remaining = expansion_remaining.min(walker.remaining);
        if walker.limited {
            let _ = (walker.on_event)(YamlImageEvent::Limited {
                root_line: document.nodes[root].line,
            });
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

impl<F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'_, F> {
    fn inspect_root(&mut self, root: usize) {
        let doc = self.document;
        if let Some(jobs) = doc.field(root, "jobs").and_then(|id| doc.mapping(id)) {
            for job in jobs.as_chunks::<2>().0 {
                self.inspect_job(job[1]);
            }
        } else if let Some(steps) = doc.sequence(root).or_else(|| {
            doc.field(root, "runs")
                .and_then(|runs| doc.field(runs, "steps"))
                .and_then(|steps| doc.sequence(steps))
        }) {
            self.inspect_steps(steps, None);
        }
    }

    fn inspect_job(&mut self, job: usize) {
        let doc = self.document;
        if self.limited || doc.mapping(job).is_none() {
            return;
        }
        self.inspect_docker_use(job, None);
        if let Some(container) = doc.field(job, "container") {
            let (p, k) = if doc.mapping(container).is_some() {
                (container, "image")
            } else {
                (job, "container")
            };
            self.inspect_field(p, k);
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
        if self.limited || self.active.len() == 256 || !self.charge(steps.len() + 1) {
            self.limited = true;
            return;
        }
        let doc = self.document;
        for &step in steps {
            if self.limited || !self.charge(doc.mapping(step).map_or(1, |m| m.len() / 2 + 1)) {
                return;
            }
            let step_alias =
                alias_line.or_else(|| doc.is_alias(step).then(|| doc.nodes[step].line));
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
                let parallel_alias = step_alias
                    .or_else(|| doc.is_alias(parallel_id).then(|| doc.nodes[parallel_id].line));
                self.inspect_steps(parallel_steps, parallel_alias);
            }
            self.active.remove(&resolved);
        }
    }

    fn inspect_docker_use(&mut self, parent: usize, alias_line: Option<usize>) {
        let doc = self.document;
        if let Some(val) = doc.field(parent, "uses") {
            if let Some(image) = doc.scalar(val).and_then(|u| u.trim().strip_prefix("docker://")) {
                let aliased = alias_line.is_some() || doc.is_alias(val);
                self.emit(parent, val, "uses", image, alias_line, aliased);
            }
        }
    }

    fn inspect_field(&mut self, parent: usize, key: &'static str) {
        let doc = self.document;
        if let Some(val) = doc.field(parent, key) {
            if let Some(image) = doc.scalar(val) {
                self.emit(parent, val, key, image, None, doc.is_alias(val));
            }
        }
    }

    fn emit(&mut self, parent: usize, val: usize, key: &'static str, image: &str, alias_line: Option<usize>, aliased: bool) {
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
            aliased: aliased || doc.is_alias(parent),
        };
        self.limited = matches!((self.on_event)(YamlImageEvent::Image(item)), ImageVisit::Limited);
    }
}
