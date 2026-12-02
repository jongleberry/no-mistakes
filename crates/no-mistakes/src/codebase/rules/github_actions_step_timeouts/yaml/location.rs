use crate::codebase::yaml_document::Document;
use granit_parser::{Scanner, StrInput, TokenType};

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
        self.job_steps_opt(job_id, count)
            .unwrap_or_else(|| fallback(1, count))
    }

    fn job_steps_opt(&self, job_id: &str, count: usize) -> Option<Vec<StepLocation>> {
        let doc = self.doc.as_ref()?;
        let &root = doc.roots().first()?;
        let (jobs_key, jobs_val) = doc.last_field_pair_merged(root, "jobs")?;
        let jobs_decl = self.declaration_line(doc, jobs_key, jobs_val);
        if self.collapses_to_declaration(doc, jobs_val, jobs_decl) {
            return Some(fallback(jobs_decl, count));
        }
        let (job_key, job_val) = doc.last_field_pair_merged(jobs_val, job_id)?;
        let job_decl = self.declaration_line(doc, job_key, job_val);
        if self.collapses_to_declaration(doc, job_val, job_decl) {
            return Some(fallback(job_decl, count));
        }
        let (steps_key, steps_val) = doc.last_field_pair_merged(job_val, "steps")?;
        let steps_decl = self.declaration_line(doc, steps_key, steps_val);
        Some(self.sequence_locations(doc, steps_decl, steps_val, count))
    }

    pub(crate) fn parallel_steps(&self, parent: StepLocation, count: usize) -> Vec<StepLocation> {
        self.parallel_steps_opt(parent, count)
            .unwrap_or_else(|| fallback(parent.line, count))
    }

    fn parallel_steps_opt(&self, parent: StepLocation, count: usize) -> Option<Vec<StepLocation>> {
        let doc = self.doc.as_ref()?;
        let parent_id = parent.node?;
        let (key, val) = doc.last_field_pair_merged(parent_id, "parallel")?;
        let decl = self.declaration_line(doc, key, val);
        Some(self.sequence_locations(doc, decl, val, count))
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
        let block_seq = !doc.nodes[seq_val].flow;
        let mut floor_line = decl_line;
        let mut result = Vec::with_capacity(count);
        for &item_id in items.iter().take(count) {
            let item_line = doc.nodes[item_id].line;
            let line = if block_seq {
                self.block_item_line(item_line, floor_line)
            } else {
                item_line
            };
            floor_line = item_line;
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

    fn block_item_line(&self, item_line: usize, floor_line: usize) -> usize {
        if self
            .lines
            .get(item_line.saturating_sub(1))
            .is_some_and(|line| is_sequence_dash(line.trim_start()))
        {
            return item_line;
        }
        let end = item_line.min(self.lines.len() + 1);
        for line_no in (floor_line + 1..end).rev() {
            let trimmed = self.lines[line_no - 1].trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || is_standalone_anchor(trimmed) {
                continue;
            }
            if is_sequence_dash(trimmed) {
                return line_no;
            }
            break;
        }
        item_line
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

fn is_sequence_dash(trimmed: &str) -> bool {
    trimmed == "-" || trimmed.starts_with("- ") || trimmed.starts_with("-\t")
}

fn is_standalone_anchor(line: &str) -> bool {
    if !line.starts_with('&') {
        return false;
    }
    let options = granit_parser::options! { emit_comments: false };
    let mut tokens = Scanner::with_options(StrInput::new(line), options);
    let _ = tokens.next();
    let Some(Ok(anchor)) = tokens.next() else {
        return false;
    };
    matches!(anchor.token_type(), TokenType::Anchor(_))
        && matches!(tokens.next(), Some(Ok(end)) if matches!(end.token_type(), TokenType::StreamEnd))
}

fn fallback(line: usize, count: usize) -> Vec<StepLocation> {
    vec![StepLocation { line, node: None }; count]
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "location_tests.rs"]
mod tests;
