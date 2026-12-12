use super::super::comment::{parse_reason_text, ReasonStatus};
use super::{CommentIndex, CommentSpan, LockReasonScope};

impl CommentIndex {
    pub(in super::super) fn status_for_ts_line(&self, line: usize) -> ReasonStatus {
        let mut status = self.eval_contiguous_above(line, |_| true);
        let same_line: Vec<_> = self
            .comments
            .iter()
            .filter(|c| c.start_line <= line && c.end_line >= line)
            .collect();
        status = status.merge(eval_group(&same_line, &self.tag));
        status
    }

    pub(in super::super) fn status_for_ts_offset(&self, line: usize, offset: u32) -> ReasonStatus {
        let Some(col) = self.col_for_offset(line, offset as usize) else {
            return self.status_for_ts_line(line);
        };
        let start = (line, col);
        let end = self.call_ends.get(&offset).copied().unwrap_or(start);
        let end_line = end.0;
        let function_scope = self.function_scope_at(offset);
        // A trailing reason after the declaration's semicolon belongs to the
        // scope just outside this arrow, which may itself be another arrow.
        let declaration_scope = match function_scope {
            Some(LockReasonScope::StandaloneArrow(start)) => start
                .checked_sub(1)
                .and_then(|pos| self.function_scope_at(pos)),
            _ => function_scope,
        };
        let same_scope = |comment: &CommentSpan| {
            comment.function_scope == function_scope || comment.function_scope == declaration_scope
        };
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
        let trailing_limit = match next_semi {
            Some((l, c)) if self.last_code_col(l) > c => (l, c),
            Some((l, _)) => (l, usize::MAX),
            None => (end_line, usize::MAX),
        };
        let in_stmt: Vec<_> = self
            .comments
            .iter()
            .filter(|c| {
                c.start_line <= end_line
                    && c.end_line >= line
                    && (c.end_line, c.end_col) >= after_prev
                    && (c.start_line, c.start_col) <= trailing_limit
                    && same_scope(c)
            })
            .collect();
        let mut status = eval_group(&in_stmt, &self.tag);
        if prev_semi.is_none() {
            status = status.merge(self.eval_contiguous_above(line, same_scope));
        }
        status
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

    pub(in super::super) fn status_for_sql_statement(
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

    pub(in super::super) fn status_for_sql_line(&self, line: usize, col: usize) -> ReasonStatus {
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
        let mut cursor = target_line.saturating_sub(1);
        let mut collected = Vec::new();
        while cursor >= 1 && !self.is_code_line(cursor) {
            let mut matched = false;
            for comment in &self.comments {
                if comment.start_line <= cursor && comment.end_line >= cursor && include(comment) {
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
        eval_group(&collected, &self.tag)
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
