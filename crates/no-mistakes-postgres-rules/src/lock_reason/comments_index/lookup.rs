use super::super::comment::{parse_reason_text, ReasonStatus};
use super::{CommentIndex, CommentSpan};

impl CommentIndex {
    pub fn status_for_ts_line(&self, line: usize) -> ReasonStatus {
        let mut status = self.eval_contiguous_above(line, |_| true);
        let same_line: Vec<_> = self
            .comments
            .iter()
            .filter(|c| c.start_line <= line && c.end_line >= line)
            .collect();
        status = status.merge(eval_group(&same_line, &self.tag));
        status
    }

    pub fn status_for_ts_offset(&self, line: usize, offset: u32) -> ReasonStatus {
        let Some(col) = self.col_for_offset(line, offset as usize) else {
            return self.status_for_ts_line(line);
        };
        let scope = self.function_scope_at(offset);
        let same_scope = |comment: &CommentSpan| {
            comment.function_scope == scope
                || scope.is_some_and(|id| {
                    self.inherited_by
                        .get(&(comment.start_line, comment.start_col))
                        == Some(&Some(id))
                })
        };
        let (comments, above) = self.ts_comments((line, col), offset);
        let in_stmt: Vec<_> = comments.into_iter().filter(|c| same_scope(c)).collect();
        let mut status = eval_group(&in_stmt, &self.tag);
        for line in above.into_iter().flatten() {
            status = status.merge(self.eval_contiguous_above(line, same_scope));
        }
        status
    }

    pub fn status_at(&self, offset: u32) -> ReasonStatus {
        self.status_for_ts_offset(self.position(offset as usize).0, offset)
    }

    fn col_for_offset(&self, line: usize, offset: usize) -> Option<usize> {
        let start = *self.line_starts.get(line.checked_sub(1)?)?;
        let end = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.source_len);
        if offset < start || offset > end {
            return None;
        }
        Some(offset - start + 1)
    }

    pub fn status_for_sql_statement(
        &self,
        start_line: usize,
        start_col: usize,
        end_line: usize,
    ) -> ReasonStatus {
        let split = self
            .semicolons
            .partition_point(|&pos| pos < (start_line, start_col));
        let prev_semi = split.checked_sub(1).map(|idx| self.semicolons[idx]);
        let next_semi = self.semicolons.get(split).copied();
        let after_prev = prev_semi.map_or((1, 1), |(l, c)| (l, c + 1));
        let trailing_limit = match next_semi {
            Some((l, c)) if l == end_line => {
                if self.last_code_col(l) > c {
                    (l, c)
                } else {
                    (l, usize::MAX)
                }
            }
            Some(pos) => pos,
            None => (end_line, usize::MAX),
        };
        let in_stmt: Vec<_> = self
            .comments
            .iter()
            .filter(|c| {
                (c.end_line, c.end_col) >= after_prev
                    && (c.start_line, c.start_col) <= trailing_limit
                    && c.end_line >= start_line
            })
            .collect();
        let mut status = eval_group(&in_stmt, &self.tag);
        let first_on_line = prev_semi.is_none_or(|(l, _)| l < start_line)
            && self.first_code_col(start_line) >= start_col;
        if first_on_line {
            status = status.merge(self.eval_contiguous_above(start_line, |_| true));
        }
        status
    }

    pub fn status_for_sql_line(&self, line: usize, col: usize) -> ReasonStatus {
        let split = self.semicolons.partition_point(|&pos| pos < (line, col));
        let prev = split.checked_sub(1).map(|idx| self.semicolons[idx]);
        let next = self.semicolons.get(split).copied();
        let start_line = (1..=line)
            .rev()
            .take_while(|&l| {
                prev.is_none_or(|(pl, pc)| l > pl || (l == pl && self.last_code_col(pl) > pc))
            })
            .filter(|&l| self.is_code_line(l))
            .last()
            .unwrap_or(line);
        let start_col = prev
            .filter(|&(l, _)| l == start_line)
            .map_or_else(|| self.first_code_col(start_line).max(1), |(_, c)| c + 1);
        let end_line = next.map_or(self.first_code_col.len().saturating_sub(1), |(l, _)| l);
        self.status_for_sql_statement(start_line, start_col, end_line)
    }

    fn eval_contiguous_above(
        &self,
        target_line: usize,
        include: impl Fn(&CommentSpan) -> bool,
    ) -> ReasonStatus {
        eval_group(&self.contiguous_above(target_line, include), &self.tag)
    }

    pub(super) fn contiguous_above(
        &self,
        target_line: usize,
        include: impl Fn(&CommentSpan) -> bool,
    ) -> Vec<&CommentSpan> {
        let mut cursor = target_line.saturating_sub(1);
        let mut collected = Vec::new();
        while cursor >= 1 && !self.is_code_line(cursor) {
            let mut matched = false;
            let first = self.comments.partition_point(|c| c.end_line < cursor);
            for comment in self.comments[first..]
                .iter()
                .take_while(|c| c.start_line <= cursor)
            {
                if include(comment) {
                    collected.push(comment);
                    matched = true;
                }
            }
            if !matched {
                break;
            }
            cursor -= 1;
        }
        collected.sort_by_key(|c| (c.start_line, c.start_col));
        collected.dedup_by_key(|c| (c.start_line, c.start_col));
        collected
    }
}

fn eval_group(comments: &[&CommentSpan], tag: &str) -> ReasonStatus {
    let mut best = ReasonStatus::Absent;
    let mut index = 0;
    while index < comments.len() {
        let comment = comments[index];
        if comment.is_line {
            let mut joined = comment.body.clone();
            let mut prev_line = comment.end_line;
            index += 1;
            while index < comments.len()
                && comments[index].is_line
                && comments[index].start_line == prev_line + 1
            {
                joined.push('\n');
                joined.push_str(&comments[index].body);
                prev_line = comments[index].end_line;
                index += 1;
            }
            best = best.merge(parse_reason_text(tag, &joined));
        } else {
            best = best.merge(parse_reason_text(tag, &comment.body));
            index += 1;
        }
        if best == ReasonStatus::Ux {
            return best;
        }
    }
    best
}
