pub(in crate::codebase::rules) use super::{
    is_sha256_pinned, ImageVisit, YamlImageEvent, YamlImageRef,
};
use crate::codebase::yaml_document::Document;
use crate::fx::{FxHashMap, FxHashSet};

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;
pub(in crate::codebase::rules) const MAX_ALIAS_FINDING_BYTES: usize = 1024 * 1024;

pub(in crate::codebase::rules) fn visit_images_from_root(
    document: &Document,
    start_root: usize,
    read_scalar: fn(&Document, usize) -> Option<&str>,
    mut on_event: impl FnMut(YamlImageEvent<'_>) -> ImageVisit,
) {
    let mut walker = ImageWalker {
        document,
        read_scalar,
        on_event: &mut on_event,
        active: FxHashSet::default(),
        normalized: FxHashMap::default(),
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
            let _ = (walker.on_event)(YamlImageEvent::Limited { root_line: document.nodes[root].line });
        }
    }
}

struct ImageWalker<'a, F> {
    document: &'a Document,
    read_scalar: fn(&Document, usize) -> Option<&str>,
    on_event: &'a mut F,
    active: FxHashSet<usize>,
    normalized: FxHashMap<(usize, bool), Option<&'a str>>,
    root_index: usize,
    remaining: usize,
    limited: bool,
}

fn alias_line_of(doc: &Document, id: usize, parent: Option<usize>) -> Option<usize> {
    parent.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line))
}

impl<'a, F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'a, F> {
    fn inspect_root(&mut self, root: usize) {
        let doc = self.document;
        if let Some(jobs_id) = doc.field(root, "jobs") {
            let jobs_alias = alias_line_of(doc, jobs_id, None);
            for job in doc.mapping(jobs_id).into_iter().flat_map(|m| m.as_chunks::<2>().0) {
                if self.limited || !self.charge(1) {
                    return;
                }
                self.inspect_job(job[1], alias_line_of(doc, job[1], jobs_alias));
            }
        } else if let Some(steps) = doc.sequence(root) {
            self.inspect_steps(steps, None);
        } else if let Some((sid, steps, runs_id)) = doc
            .field(root, "runs")
            .and_then(|r| doc.field(r, "steps").and_then(|s| Some((s, doc.sequence(s)?, r))))
        {
            self.inspect_steps(steps, alias_line_of(doc, sid, alias_line_of(doc, runs_id, None)));
        }
    }

    fn map_cost(&self, id: usize) -> usize {
        self.document.mapping(id).map_or(1, |m| m.len() / 2 + 1)
    }

    fn inspect_job(&mut self, job: usize, alias_line: Option<usize>) {
        let doc = self.document;
        if self.limited || doc.mapping(job).is_none() || !self.charge(self.map_cost(job)) {
            return;
        }
        self.inspect_field(job, "uses", alias_line, true);
        if let Some(c) = doc.field(job, "container") {
            let (p, k, a) = if doc.mapping(c).is_some() {
                if !self.charge(self.map_cost(c)) {
                    return;
                }
                (c, "image", alias_line_of(doc, c, alias_line))
            } else {
                (job, "container", alias_line)
            };
            self.inspect_field(p, k, a, false);
        }
        self.inspect_services(job, alias_line);
        if let Some((sid, steps)) = doc.field(job, "steps").and_then(|id| Some((id, doc.sequence(id)?))) {
            self.inspect_steps(steps, alias_line_of(doc, sid, alias_line));
        }
    }

    fn inspect_services(&mut self, job: usize, alias_line: Option<usize>) {
        let doc = self.document;
        let Some(sid) = doc.field(job, "services") else {
            return;
        };
        let svc_alias = alias_line_of(doc, sid, alias_line);
        if let Some(services) = doc.mapping(sid) {
            for svc in services.as_chunks::<2>().0 {
                if self.limited || !self.charge(self.map_cost(svc[1])) {
                    return;
                }
                let item_alias = alias_line_of(doc, svc[1], svc_alias);
                if doc.mapping(svc[1]).is_some() {
                    self.inspect_field(svc[1], "image", item_alias, false);
                } else if let Some(img) = self.normalize_scalar(svc[1], false) {
                    self.emit(svc[1], "services", img, item_alias, doc.nodes[svc[0]].line);
                }
            }
        } else if let Some(img) = self.normalize_scalar(sid, false).filter(|s| s.contains("${{")) {
            self.emit_field(job, sid, "services", img, svc_alias);
        }
    }

    fn charge(&mut self, cost: usize) -> bool {
        if let Some(remaining) = self.remaining.checked_sub(cost) {
            self.remaining = remaining;
            true
        } else {
            self.remaining = 0;
            self.limited = true;
            false
        }
    }

    fn inspect_steps(&mut self, steps: &[usize], alias_line: Option<usize>) {
        if self.limited || self.active.len() == 256 || !self.charge(steps.len() + 1) {
            self.limited = true;
            return;
        }
        let doc = self.document;
        for &step in steps {
            if self.limited || !self.charge(self.map_cost(step)) {
                return;
            }
            let step_alias = alias_line_of(doc, step, alias_line);
            self.inspect_field(step, "uses", step_alias, true);
            if let Some(pid) = (!self.limited).then(|| doc.field(step, "parallel")).flatten() {
                let resolved = doc.resolved_id(pid);
                if self.active.insert(resolved) {
                    if let Some(psteps) = doc.sequence(pid) {
                        self.inspect_steps(psteps, alias_line_of(doc, pid, step_alias));
                    }
                    self.active.remove(&resolved);
                }
            }
        }
    }

    fn normalize_scalar(&mut self, val: usize, docker_use: bool) -> Option<&'a str> {
        let key = (self.document.resolved_id(val), docker_use);
        *self.normalized.entry(key).or_insert_with(|| {
            let raw = (self.read_scalar)(self.document, val)?;
            if docker_use {
                raw.trim().strip_prefix("docker://").map(str::trim)
            } else {
                (!raw.is_empty() && raw != "docker://").then(|| {
                    let t = raw.trim();
                    t.strip_prefix("docker://").unwrap_or(t).trim()
                })
            }
        })
    }

    fn inspect_field(&mut self, parent: usize, key: &'static str, alias_line: Option<usize>, docker_use: bool) {
        if let Some((v, img)) = self.document.field(parent, key).and_then(|v| Some((v, self.normalize_scalar(v, docker_use)?))) {
            self.emit_field(parent, v, key, img, alias_line);
        }
    }

    fn emit_field(&mut self, parent: usize, val: usize, key: &'static str, image: &'a str, alias_line: Option<usize>) {
        let doc = self.document;
        let alias_line = alias_line_of(doc, parent, alias_line);
        let field_line = doc.field_line(parent, key).unwrap_or(doc.nodes[parent].line);
        self.emit(val, key, image, alias_line, field_line);
    }

    fn emit(&mut self, val: usize, key: &'static str, image: &'a str, alias_line: Option<usize>, field_line: usize) {
        if self.limited {
            return;
        }
        let doc = self.document;
        let line = alias_line.unwrap_or(field_line);
        let aliased = alias_line.is_some() || doc.is_alias(val);
        let item = YamlImageRef { root_index: self.root_index, resolved_id: doc.resolved_id(val), line, key, image, aliased };
        self.limited = matches!((self.on_event)(YamlImageEvent::Image(item)), ImageVisit::Limited);
    }
}
