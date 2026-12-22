use super::{CommentIndex, CommentSpan, LockSites};
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;

impl CommentIndex {
    pub fn for_ts(
        source: &str,
        syntax: &LockReasonSyntax,
        spans: &[(u32, u32)],
        locks: &LockSites,
    ) -> Self {
        let mut index = Self::empty(source);
        index.line_starts = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(byte, _)| byte + 1))
            .collect();
        index.semicolons = syntax
            .semicolons
            .iter()
            .map(|&byte| index.position(byte as usize))
            .collect();
        index.declarations.clone_from(&syntax.declarations);
        index.statements.clone_from(&syntax.statements);
        index.block_opens.clone_from(&syntax.block_opens);
        index.siblings.clone_from(&syntax.siblings);
        index.lock_offsets = locks.offsets();
        index.call_ends = syntax
            .call_ends
            .iter()
            .map(|(&start, &end)| (start, index.position(end as usize)))
            .collect();
        index
            .function_scope_changes
            .clone_from(&syntax.function_scope_changes);

        let mut before = 0;
        for &(start, end) in spans {
            let (start, end) = (start as usize, end as usize);
            index.mark_ts_code(source, before, start);
            index.push_ts_comment(source, start, end);
            before = end;
        }
        index.mark_ts_code(source, before, source.len());
        index.index_arrow_parents(syntax, locks);
        index
    }

    // Index the scopes that can actually reach each comment. A direct call
    // keeps its own reason. Two different arrows cannot inherit the same one.
    fn index_arrow_parents(&mut self, syntax: &LockReasonSyntax, locks: &LockSites) {
        if syntax.arrow_parents.is_empty() {
            return;
        }
        let mut claims = no_mistakes_postgres_engine::fx::FxHashMap::default();
        // Process executors first. SQL alternatives can discover additional
        // comments but must not compete with their own execution.
        let mut direct = no_mistakes_postgres_engine::fx::FxHashSet::default();
        let calls = locks.calls.iter().map(|&offset| (offset, offset));
        for (execution, offset) in calls.chain(locks.origins.iter().copied()) {
            let start = self.position(offset as usize);
            let scope = self.function_scope_at(offset);
            // Each entry leads to the enclosing scope. Argument callbacks
            // have no entry, so a declaration reason cannot cross one.
            let eligible = |c: &CommentSpan| {
                std::iter::successors(Some(scope), |current| {
                    current.and_then(|id| syntax.arrow_parents.get(&id).copied())
                })
                .any(|ancestor| ancestor == c.function_scope)
            };
            let (comments, above) = self.ts_comments(start, offset);
            let preceding = above
                .into_iter()
                .flatten()
                .map(|line| self.contiguous_above(line, eligible));
            for comment in comments
                .into_iter()
                .filter(|c| eligible(c))
                .chain(preceding.flatten())
            {
                let key = (execution, comment.start_line, comment.start_col);
                if execution == offset {
                    direct.insert(key);
                } else if direct.contains(&key) {
                    continue;
                }
                let owner = scope.filter(|_| comment.function_scope != scope);
                claims
                    .entry((comment.start_line, comment.start_col))
                    .and_modify(|current| {
                        if *current != owner {
                            *current = None;
                        }
                    })
                    .or_insert(owner);
            }
        }
        self.inherited_by = claims;
    }

    pub(super) fn ts_comments(
        &self,
        start: (usize, usize),
        offset: u32,
    ) -> (Vec<&CommentSpan>, [Option<usize>; 2]) {
        let line = start.0;
        let statement = self.statement_at(offset);
        let end =
            self.call_ends.get(&offset).copied().unwrap_or_else(|| {
                statement.map_or(start, |(_, end, _)| self.position(end as usize))
            });
        let end_line = end.0;
        let before_call = self.semicolons.partition_point(|&pos| pos < start);
        let prev_semi = before_call
            .checked_sub(1)
            .map(|idx| self.semicolons[idx])
            .filter(|&(l, _)| l == line);
        // A semicolon in a callback body cannot end the surrounding call's statement.
        let after_call = self.semicolons.partition_point(|&pos| pos < end);
        let next_semi = self
            .semicolons
            .get(after_call)
            .copied()
            .filter(|&(l, _)| l <= end_line);
        let after_prev = prev_semi.map_or((1, 1), |(l, c)| (l, c + 1));
        let cut = statement.is_some_and(|(_, _, cut)| cut);
        let trailing_limit = match next_semi {
            _ if cut => end,
            Some((l, c)) if self.last_code_col(l) > c => (l, c),
            Some((l, _)) => (l, usize::MAX),
            None => (end_line, usize::MAX),
        };
        let trailing_limit = self
            .sibling_limit(offset)
            .map_or(trailing_limit, |l| l.min(trailing_limit));
        let first = self
            .comments
            .partition_point(|c| (c.end_line, c.end_col) < after_prev.max((line, 1)));
        let rest = &self.comments[first..];
        let count = rest.partition_point(|c| {
            (c.start_line, c.start_col, u8::from(cut)) <= (trailing_limit.0, trailing_limit.1, 0)
        });
        let earlier = self.earlier_sibling_spans(offset);
        let comments = rest[..count].iter().filter(|c| {
            let at = (c.start_line, c.start_col);
            !earlier.iter().any(|&(start, end)| start <= at && at < end)
        });
        let declaration = self
            .declarations
            .get(&offset)
            .copied()
            .or(statement.map(|(start, ..)| start))
            .map(|byte| self.position(byte as usize))
            .filter(|&(row, col)| {
                row < line
                    && self
                        .semicolons
                        .get(self.semicolons.partition_point(|&pos| pos < (row, 1)))
                        .is_none_or(|&pos| pos >= (row, col))
            })
            .map(|pos| pos.0);
        (
            comments.collect(),
            [prev_semi.is_none().then_some(line), declaration],
        )
    }

    pub(super) fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= offset);
        (line, offset - self.line_starts[line - 1] + 1)
    }

    fn mark_ts_code(&mut self, source: &str, start: usize, end: usize) {
        let mut offset = start;
        let (mut line, _) = self.position(start);
        for segment in source[start..end].split_inclusive('\n') {
            let code = segment.trim();
            if !code.is_empty() {
                let leading = segment.len() - segment.trim_start().len();
                let column = offset + leading - self.line_starts[line - 1] + 1;
                self.mark_code(line, column);
                self.mark_code(line, column + code.len() - 1);
            }
            offset += segment.len();
            line += 1;
        }
    }

    fn push_ts_comment(&mut self, source: &str, start: usize, end: usize) {
        let start_position = self.position(start);
        let end_position = self.position(end);
        let function_scope = self.function_scope_at(start as u32);
        let comment = &source[start..end];
        if let Some(body) = comment.strip_prefix("//") {
            self.push_comment(start_position, end_position, body, true, function_scope);
        } else if let Some(body) = comment
            .strip_prefix("/*")
            .and_then(|body| body.strip_suffix("*/"))
        {
            self.push_comment(start_position, end_position, body, false, function_scope);
        }
    }
}
