use crate::codebase::postgres::check_analysis::file::LockReasonSyntax;
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

mod lexers;
mod lookup;
mod scan;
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

pub(super) struct CommentIndex {
    comments: Vec<CommentSpan>,
    tag: String,
    first_code_col: Vec<usize>,
    last_code_col: Vec<usize>,
    semicolons: Vec<(usize, usize)>,
    line_starts: Vec<usize>,
    source_len: usize,
    inherited_by: crate::fx::FxHashMap<(usize, usize), Option<u32>>,
    declarations: crate::fx::FxHashMap<u32, u32>,
    call_ends: crate::fx::FxHashMap<u32, (usize, usize)>,
    function_scope_changes: Vec<(u32, Option<u32>)>,
}

impl CommentIndex {
    pub(super) fn for_sql(source: &str) -> Self {
        scan::for_sql(source)
    }

    pub(super) fn with_marker(mut self, marker: &str) -> Self {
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
        }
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
pub(super) struct LockSites {
    pub(super) calls: Vec<u32>,
    pub(super) origins: Vec<(u32, u32)>,
}

pub(super) struct TsComments<'a> {
    pub(super) path: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) syntax: Option<&'a LockReasonSyntax>,
    pub(super) marker: &'a str,
    pub(super) spans: &'a [(u32, u32)],
    pub(super) locks: LockSites,
    pub(super) index: Option<CommentIndex>,
}

impl TsComments<'_> {
    pub(super) fn get(&mut self) -> Option<&CommentIndex> {
        if self.index.is_none() {
            let syntax = self.syntax?;
            let source = self.sources.read_source_path(self.path).ok()?;
            self.index = Some(
                CommentIndex::for_ts(&source, syntax, self.spans, &self.locks)
                    .with_marker(self.marker),
            );
        }
        self.index.as_ref()
    }
}
