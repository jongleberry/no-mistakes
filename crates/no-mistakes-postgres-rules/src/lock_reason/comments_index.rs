use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_rule_kernel::source_access::{reread_source, RuleSources};
use std::path::Path;

mod lexers;
mod lookup;
pub(super) mod ordering;
mod scan;
mod statements;
#[cfg(test)]
mod tests;
mod typescript;

#[derive(Debug)]
struct CommentSpan {
    start_line: usize,
    start_col: usize,
    end_line: usize,
    end_col: usize,
    body: String,
    is_line: bool,
    function_scope: Option<u32>,
}

pub struct CommentIndex {
    comments: Vec<CommentSpan>,
    tag: String,
    first_code_col: Vec<usize>,
    last_code_col: Vec<usize>,
    semicolons: Vec<(usize, usize)>,
    line_starts: Vec<usize>,
    source_len: usize,
    inherited_by: no_mistakes_postgres_engine::fx::FxHashMap<(usize, usize), Option<u32>>,
    declarations: no_mistakes_postgres_engine::fx::FxHashMap<u32, u32>,
    call_ends: no_mistakes_postgres_engine::fx::FxHashMap<u32, (usize, usize)>,
    function_scope_changes: Vec<(u32, Option<u32>)>,
    statements: Vec<(u32, u32)>,
    /// TypeScript statement ranges, only for finding the line a lock's
    /// statement starts on. They do not widen any trailing-comment window.
    statement_heads: Vec<(u32, u32)>,
    /// Arrows a reason above their statement reaches into, with their parent.
    sole_arrows: no_mistakes_postgres_engine::fx::FxHashMap<u32, Option<u32>>,
    ordering_statements: Vec<no_mistakes_postgres_engine::lock_reason::OrderingStatement>,
    block_opens: Vec<u32>,
    siblings: Vec<no_mistakes_postgres_engine::prepared::rust_sql::call_sites::Sibling>,
    lock_offsets: Vec<u32>,
}

impl CommentIndex {
    pub fn for_sql(source: &str) -> Self {
        scan::for_sql(source)
    }

    pub fn with_marker(mut self, marker: &str) -> Self {
        self.tag = format!("{}:", marker.to_ascii_lowercase());
        self
    }

    fn empty(source: &str) -> Self {
        let lines = source.bytes().filter(|&b| b == b'\n').count() + 2;
        Self {
            comments: Vec::new(),
            tag: format!("{}:", super::comment::DEFAULT_MARKER),
            first_code_col: vec![0; lines],
            last_code_col: vec![0; lines],
            semicolons: Vec::new(),
            line_starts: Vec::new(),
            source_len: source.len(),
            inherited_by: Default::default(),
            declarations: Default::default(),
            call_ends: Default::default(),
            function_scope_changes: Vec::new(),
            statements: Vec::new(),
            statement_heads: Vec::new(),
            sole_arrows: Default::default(),
            ordering_statements: Vec::new(),
            block_opens: Vec::new(),
            siblings: Vec::new(),
            lock_offsets: Vec::new(),
        }
    }

    fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= offset);
        (line, offset - self.line_starts[line - 1] + 1)
    }

    fn mark_code(&mut self, line: usize, col: usize) {
        if self.first_code_col[line] == 0 || col < self.first_code_col[line] {
            self.first_code_col[line] = col;
        }
        if col > self.last_code_col[line] {
            self.last_code_col[line] = col;
        }
    }

    fn is_code_line(&self, line: usize) -> bool {
        self.first_code_col.get(line).copied().unwrap_or(0) != 0
    }

    fn first_code_col(&self, line: usize) -> usize {
        self.first_code_col.get(line).copied().unwrap_or(0)
    }

    fn last_code_col(&self, line: usize) -> usize {
        self.last_code_col.get(line).copied().unwrap_or(0)
    }

    fn push_comment(
        &mut self,
        (start_line, start_col): (usize, usize),
        (end_line, end_col): (usize, usize),
        body: &str,
        is_line: bool,
        function_scope: Option<u32>,
    ) {
        self.comments.push(CommentSpan {
            start_line,
            start_col,
            end_line,
            end_col,
            body: body.to_owned(),
            is_line,
            function_scope,
        });
    }

    fn function_scope_at(&self, offset: u32) -> Option<u32> {
        let end = self
            .function_scope_changes
            .partition_point(|&(boundary, _)| boundary <= offset);
        self.function_scope_changes[..end]
            .last()
            .and_then(|&(_, scope)| scope)
    }
}

#[derive(Default)]
pub struct LockSites {
    pub calls: Vec<u32>,
    pub origins: Vec<(u32, u32)>,
}

impl LockSites {
    /// Every lock offset, sorted.
    fn offsets(&self) -> Vec<u32> {
        let mut all: Vec<u32> = self
            .calls
            .iter()
            .copied()
            .chain(self.origins.iter().map(|&(_, offset)| offset))
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

pub struct TsComments<'a> {
    pub path: &'a Path,
    pub fragments: &'a super::FragmentReasons,
    pub sources: &'a dyn RuleSources,
    pub syntax: Option<&'a LockReasonSyntax>,
    pub marker: &'a str,
    pub spans: &'a [(u32, u32)],
    pub locks: LockSites,
    pub index: Option<CommentIndex>,
}

impl TsComments<'_> {
    pub fn get(&mut self) -> Option<&CommentIndex> {
        if self.index.is_none() {
            let syntax = self.syntax?;
            let source = reread_source(self.sources, self.path)?;
            self.index = Some(
                CommentIndex::for_ts(&source, syntax, self.spans, &self.locks)
                    .with_marker(self.marker),
            );
        }
        self.index.as_ref()
    }
}
