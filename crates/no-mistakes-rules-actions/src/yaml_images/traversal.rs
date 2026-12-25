use super::{alias_line_of, ImageTraversal, ImageVisit, ImageWalker, YamlImageEvent};

impl<F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'_, F> {
    pub(super) fn inspect_root(&mut self, root: usize) {
        let doc = self.document;
        if matches!(
            self.traversal,
            ImageTraversal::ContainerPolicy { action: true }
        ) {
            self.inspect_composite(root);
            return;
        }
        if let Some((jobs_id, jobs)) = doc
            .field(root, "jobs")
            .and_then(|id| Some((id, doc.mapping(id)?)))
        {
            let alias = self
                .traversal
                .tracks_occurrences()
                .then(|| alias_line_of(doc, jobs_id, None))
                .flatten();
            for entry in jobs.as_chunks::<2>().0 {
                if self.traversal.tracks_occurrences() && (self.limited || !self.charge(1)) {
                    return;
                }
                self.inspect_job(entry[1], self.occurrence_alias(entry[1], alias));
            }
        } else if let Some(steps) = doc.sequence(root) {
            self.inspect_steps(steps, None);
        } else if matches!(self.traversal, ImageTraversal::PinnedHash) {
            self.inspect_composite(root);
        }
    }

    fn inspect_composite(&mut self, root: usize) {
        let doc = self.document;
        // A Docker action names its image in `runs.image`; only `docker://`
        // values are images, since `Dockerfile` paths are built.
        if self.traversal.tracks_occurrences() {
            if let Some(runs) = doc.field(root, "runs") {
                self.inspect_field(runs, "image", self.occurrence_alias(runs, None), true);
            }
        }
        if let Some((sid, steps, runs_id)) = doc.field(root, "runs").and_then(|r| {
            doc.field(r, "steps")
                .and_then(|s| Some((s, doc.sequence(s)?, r)))
        }) {
            self.inspect_steps(
                steps,
                self.occurrence_alias(sid, self.occurrence_alias(runs_id, None)),
            );
        }
    }

    fn occurrence_alias(&self, id: usize, parent: Option<usize>) -> Option<usize> {
        if self.traversal.tracks_occurrences() {
            alias_line_of(self.document, id, parent)
        } else {
            parent
        }
    }

    fn charge_mapping(&mut self, id: usize) -> bool {
        !self.traversal.tracks_occurrences() || self.charge(self.map_cost(id))
    }

    fn map_cost(&self, id: usize) -> usize {
        self.document
            .mapping(id)
            .map_or(1, |mapping| mapping.len() / 2 + 1)
    }

    fn inspect_job(&mut self, job: usize, alias_line: Option<usize>) {
        let doc = self.document;
        if doc.mapping(job).is_none()
            || (self.traversal.tracks_occurrences() && self.limited)
            || !self.charge_mapping(job)
        {
            return;
        }
        self.inspect_field(job, "uses", alias_line, true);
        if let Some(c) = doc.field(job, "container") {
            let (p, k, a) = if doc.mapping(c).is_some() {
                if !self.charge_mapping(c) {
                    return;
                }
                (c, "image", self.occurrence_alias(c, alias_line))
            } else {
                (job, "container", alias_line)
            };
            self.inspect_field(p, k, a, false);
        }
        self.inspect_services(job, alias_line);
        if let Some((sid, steps)) = doc
            .field(job, "steps")
            .and_then(|id| Some((id, doc.sequence(id)?)))
        {
            self.inspect_steps(steps, self.occurrence_alias(sid, alias_line));
        }
    }

    fn inspect_services(&mut self, job: usize, alias_line: Option<usize>) {
        let doc = self.document;
        let Some(sid) = doc.field(job, "services") else {
            return;
        };
        let svc_alias = self.occurrence_alias(sid, alias_line);
        if let Some(services) = doc.mapping(sid) {
            for svc in services.as_chunks::<2>().0 {
                if (self.traversal.tracks_occurrences() && self.limited)
                    || !self.charge_mapping(svc[1])
                {
                    return;
                }
                let item_alias = self.occurrence_alias(svc[1], svc_alias);
                if doc.mapping(svc[1]).is_some() {
                    self.inspect_field(svc[1], "image", item_alias, false);
                } else if self.traversal.tracks_occurrences() {
                    let Some(img) = self.normalize_scalar(svc[1], false) else {
                        continue;
                    };
                    let line = doc.nodes[svc[0]].line;
                    self.emit(svc[1], 0, "services", img, item_alias, line);
                }
            }
        } else if self.traversal.tracks_occurrences() {
            if let Some(img) = self
                .normalize_scalar(sid, false)
                .flatten()
                .filter(|s| s.contains("${{"))
            {
                self.emit_field(job, sid, "services", Some(img), svc_alias);
            }
        }
    }

    pub(super) fn charge(&mut self, cost: usize) -> bool {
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
        if (self.traversal.tracks_occurrences() && self.limited)
            || self.active.len() == 256
            || !self.charge(steps.len() + 1)
        {
            self.limited = true;
            return;
        }
        let doc = self.document;
        for &step in steps {
            if !self.charge(self.map_cost(step)) {
                return;
            }
            let step_alias = alias_line_of(doc, step, alias_line);
            self.inspect_field(step, "uses", step_alias, true);
            if self.traversal.tracks_occurrences() {
                self.inspect_buildx(step, step_alias);
            }
            if self.limited {
                return;
            }
            if let Some(pid) = doc.field(step, "parallel") {
                let resolved = doc.resolved_id(pid);
                if self.active.insert(resolved) {
                    if let Some(psteps) = doc.sequence(pid) {
                        self.inspect_steps(psteps, alias_line_of(doc, pid, step_alias));
                    }
                    self.active.remove(&resolved);
                    if self.limited {
                        return;
                    }
                }
            }
        }
    }
}
