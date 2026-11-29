use crate::codebase::yaml_document::Document;

#[derive(Clone, Copy)]
pub(crate) struct StepLocation {
    pub(crate) line: usize,
    pub(crate) node: Option<usize>,
}

// Return an inline declaration for aliases and single-line next-line flow
// collections; otherwise locate the authored sequence item for precise suppressions.
pub(crate) struct StepLocations<'a> {
    lines: Vec<&'a str>,
    doc: Option<Document>,
}

impl<'a> StepLocations<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            lines: source.lines().collect(),
            doc: Document::parse(source),
        }
    }

    pub(crate) fn job_steps(&self, job_id: &str, count: usize) -> Vec<StepLocation> {
        let Some(doc) = &self.doc else {
            return fallback(1, count);
        };
        let Some(&root) = doc.roots().first() else {
            return fallback(1, count);
        };
        let Some((jobs_key, jobs_val)) = doc.last_field_pair_merged(root, "jobs") else {
            return fallback(1, count);
        };
        let jobs_decl = self.declaration_line(doc, jobs_key, jobs_val);
        if self.collapses_to_declaration(doc, jobs_val, jobs_decl) {
            return fallback(jobs_decl, count);
        }
        let Some((job_key, job_val)) = doc.last_field_pair_merged(jobs_val, job_id) else {
            return fallback(1, count);
        };
        let job_decl = self.declaration_line(doc, job_key, job_val);
        if self.collapses_to_declaration(doc, job_val, job_decl) {
            return fallback(job_decl, count);
        }
        let Some((steps_key, steps_val)) = doc.last_field_pair_merged(job_val, "steps") else {
            return fallback(1, count);
        };
        let steps_decl = self.declaration_line(doc, steps_key, steps_val);
        self.sequence_locations(doc, steps_decl, steps_val, count)
    }

    pub(crate) fn parallel_steps(&self, parent: StepLocation, count: usize) -> Vec<StepLocation> {
        let (Some(doc), Some(parent_id)) = (&self.doc, parent.node) else {
            return fallback(parent.line, count);
        };
        let Some((key, val)) = doc.last_field_pair_merged(parent_id, "parallel") else {
            return fallback(parent.line, count);
        };
        let decl = self.declaration_line(doc, key, val);
        self.sequence_locations(doc, decl, val, count)
    }

    fn sequence_locations(
        &self,
        doc: &Document,
        decl_line: usize,
        seq_val: usize,
        count: usize,
    ) -> Vec<StepLocation> {
        if self.collapses_to_declaration(doc, seq_val, decl_line) {
            return fallback(decl_line, count);
        }
        let Some(items) = doc.sequence(seq_val) else {
            return fallback(decl_line, count);
        };
        let mut result = Vec::with_capacity(count);
        for &item_id in items.iter().take(count) {
            let line = doc.nodes[item_id].line;
            let node = (!doc.is_alias(item_id)).then_some(item_id);
            result.push(StepLocation { line, node });
        }
        result.resize(
            count,
            StepLocation {
                line: decl_line,
                node: None,
            },
        );
        result
    }

    fn declaration_line(&self, doc: &Document, key: usize, val: usize) -> usize {
        let key_line = doc.nodes[key].line;
        let val_line = doc.nodes[val].line;
        if val_line > key_line
            && self
                .lines
                .get(val_line - 1)
                .is_some_and(|line| line.trim_start().starts_with(':'))
        {
            val_line
        } else {
            key_line
        }
    }

    fn collapses_to_declaration(&self, doc: &Document, val: usize, decl_line: usize) -> bool {
        if doc.is_alias(val) {
            return true;
        }
        let node = &doc.nodes[val];
        node.flow && node.line > decl_line && node.end_line == node.line
    }
}

fn fallback(line: usize, count: usize) -> Vec<StepLocation> {
    vec![StepLocation { line, node: None }; count]
}
