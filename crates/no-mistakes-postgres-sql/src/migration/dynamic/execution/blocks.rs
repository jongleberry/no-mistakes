use super::{unquoted_word, Scope, StepState, Token, TokenWithSpan};

pub(in crate::migration) fn has_exception_handler(tokens: &[TokenWithSpan]) -> bool {
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .peekable();
    while let Some(token) = code.next() {
        if unquoted_word(token, "EXCEPTION")
            && code.peek().is_some_and(|next| unquoted_word(next, "WHEN"))
        {
            return true;
        }
    }
    false
}

pub(super) struct Block {
    pub(super) kind: &'static str,
    pub(super) label: Option<String>,
    pub(super) statement: usize,
    pub(super) commit_at_entry: Option<usize>,
    pub(super) has_continue_after_commit: bool,
    pub(super) has_executable: bool,
}

impl Scope {
    pub(super) fn push_block(&mut self, kind: &'static str, statement: usize) {
        let label = match kind {
            "BEGIN" | "LOOP" => self.pending_label.take(),
            _ => None,
        };
        self.blocks.push(Block {
            kind,
            label,
            statement,
            commit_at_entry: self.last_commit,
            has_continue_after_commit: false,
            has_executable: false,
        });
    }

    pub(super) fn mark_begin_executable(&mut self) {
        for block in &mut self.blocks {
            if block.kind == "BEGIN" {
                block.has_executable = true;
            }
        }
    }

    pub(super) fn close_block(&mut self, kind: &str, branch_stopped: &mut bool) {
        let Some(position) = self.blocks.iter().rposition(|block| block.kind == kind) else {
            return;
        };
        if kind == "LOOP"
            && self.blocks[position..]
                .iter()
                .any(|block| self.restarts_commit_loop(position, block))
        {
            self.closed_commit_loop = true;
        }
        self.blocks.truncate(position);
        if self.raised_at.is_some_and(|depth| position < depth) {
            // The containing block's handler can still catch the exception.
            self.raised_at = (position > 0).then_some(position);
            self.execution_stopped = self.raised_at.is_none();
        }
        if self.returned_at.is_some_and(|depth| position < depth) {
            self.returned_at = None;
            *branch_stopped = false;
        }
        if let Some(skip) = &mut self.skipped_until {
            if position < skip.until_depth {
                self.skipped_until = None;
            } else {
                skip.origin_depth = skip.origin_depth.min(position);
            }
        }
        if self
            .jump_targets
            .last()
            .is_some_and(|depth| position < *depth)
        {
            drop(self.jump_targets.split_off(&(position + 1)));
        }
    }

    pub(super) fn step_block_token(
        &mut self,
        code: &[&TokenWithSpan],
        at: usize,
        statement: usize,
        state: &mut StepState,
    ) -> (usize, bool) {
        let token = code[at];
        if ["ELSE", "ELSIF", "ELSEIF", "WHEN"]
            .into_iter()
            .any(|sibling| unquoted_word(token, sibling))
            && self.returned_at == Some(self.blocks.len())
        {
            self.returned_at = None;
            state.branch_stopped = false;
        } else if unquoted_word(token, "END") {
            let kind = code
                .get(at + 1)
                .and_then(|token| {
                    ["IF", "CASE", "LOOP"]
                        .into_iter()
                        .find(|kind| unquoted_word(token, kind))
                })
                .unwrap_or("BEGIN");
            self.close_block(kind, &mut state.branch_stopped);
            let next_at = at + usize::from(kind != "BEGIN");
            let stop = (kind == "BEGIN" || kind == "LOOP")
                && code.get(next_at + 1..).is_some_and(has_closing_label);
            return (next_at, stop);
        } else if ["FOR", "FOREACH", "WHILE"]
            .iter()
            .any(|head| unquoted_word(token, head))
        {
            self.push_block("LOOP", statement);
        } else if let Some(kind) = control(token).filter(|kind| {
            *kind != "EXCEPTION"
                || code
                    .get(at + 1)
                    .is_some_and(|next| unquoted_word(next, "WHEN"))
        }) {
            if kind == "EXCEPTION" {
                self.enter_handler(statement, state);
            }
            self.push_block(kind, statement);
        }
        (at, false)
    }
}

pub(super) fn has_closing_label(code: &[&TokenWithSpan]) -> bool {
    let [label] = code else {
        return false;
    };
    if let Token::Word(word) = &label.token {
        return crate::source::plpgsql_label_word(word);
    }
    false
}

pub(in crate::migration) fn branch_header_end(code: &[&TokenWithSpan], at: usize) -> Option<usize> {
    let boundary = if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|head| unquoted_word(code[at], head))
    {
        "LOOP"
    } else if ["IF", "ELSIF", "ELSEIF", "WHEN"]
        .iter()
        .any(|head| unquoted_word(code[at], head))
    {
        "THEN"
    } else {
        return None;
    };
    crate::parse::procedural_boundary::find(
        code.iter()
            .enumerate()
            .skip(at + 1)
            .map(|(at, token)| (at, &token.token)),
        boundary,
    )
}

pub(super) fn control(token: &TokenWithSpan) -> Option<&'static str> {
    ["BEGIN", "IF", "CASE", "LOOP", "EXCEPTION"]
        .into_iter()
        .find(|kind| unquoted_word(token, kind))
}

pub(super) fn starts_sql(token: &TokenWithSpan) -> bool {
    [
        "CREATE", "ALTER", "DROP", "EXECUTE", "SELECT", "INSERT", "UPDATE", "DELETE", "RETURN",
        "PERFORM", "CALL",
    ]
    .into_iter()
    .any(|kind| unquoted_word(token, kind))
        || matches!(token.token, Token::Assignment | Token::Eq)
}

pub(super) fn procedure_call(code: &[&TokenWithSpan]) -> bool {
    use sqlparser::{ast::Statement, dialect::PostgreSqlDialect, parser::Parser};
    if !code
        .first()
        .is_some_and(|token| unquoted_word(token, "CALL"))
    {
        return false;
    }
    let tokens = code.iter().map(|token| (*token).clone()).collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    matches!(parser.parse_statement(), Ok(Statement::Call(_)))
        && parser.peek_token().token == Token::EOF
}
