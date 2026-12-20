use super::{strength, Lexeme};
use sqlparser::ast::{CreatePolicyCommand, LockType, Spanned, Statement};
use sqlparser::tokenizer::Token;

impl crate::lock_inventory::Collector<'_> {
    pub(crate) fn exclude_non_query_for(
        &self,
        statement: &Statement,
        fallback_start: sqlparser::tokenizer::Location,
        executed: bool,
        excluded: &mut crate::fx::FxHashSet<(usize, usize)>,
    ) {
        let span = statement.span();
        let start = if span.start.line > 0 {
            span.start
        } else {
            fallback_start
        };
        let Some(segment) = self.primary.at(start) else {
            return;
        };
        let tokens = &segment.tokens[segment.index_at(start)..];
        if !executed && matches!(statement, Statement::Explain { .. }) {
            let in_stmt = tokens
                .iter()
                .take_while(|token| span.end.line == 0 || token.at() < span.end);
            for token in in_stmt.filter(|token| token.word("for")) {
                excluded.insert((token.at().line as usize, token.at().column as usize));
            }
        } else if let Statement::CreatePolicy(policy) = statement {
            if policy.command == Some(CreatePolicyCommand::Update) {
                let depth = tokens.first().map_or(0, |token| token.depth);
                for (index, token) in tokens.iter().enumerate() {
                    if token.depth == depth && (token.word("using") || token.word("with")) {
                        break;
                    }
                    if token.depth == depth
                        && token.word("for")
                        && tokens
                            .get(index + 1)
                            .is_some_and(|next| next.word("update"))
                    {
                        excluded.insert((token.at().line as usize, token.at().column as usize));
                        break;
                    }
                }
            }
        }
    }

    /// Procedural recovery can accept a control statement without projecting
    /// its nested query. Check each physical clause before remapping body lines.
    pub(crate) fn has_unprojected_row_lock(
        &self,
        excluded: &crate::fx::FxHashSet<(usize, usize)>,
        procedural: bool,
    ) -> bool {
        let recorded: crate::fx::FxHashSet<_> = self
            .inventory
            .iter()
            .map(|lock| (lock.line, lock.column))
            .collect();
        self.primary.segments.iter().any(|segment| {
            segment.tokens.iter().enumerate().any(|(index, token)| {
                let tail = &segment.tokens[index + 1..];
                let pos = (token.at().line as usize, token.at().column as usize);
                token.word("for")
                    && (strength(LockType::Update, tail).is_some()
                        || strength(LockType::Share, tail).is_some())
                    && !recorded.contains(&pos)
                    && !excluded.contains(&pos)
                    && !(procedural && is_for_loop_header(&segment.tokens, index))
            })
        })
    }
}

fn is_for_loop_header(tokens: &[Lexeme<'_>], index: usize) -> bool {
    if tokens[index].depth != 0 {
        return false;
    }
    let prefix_ok = index == 0
        || matches!(tokens[index - 1].token(), Token::ShiftRight)
        || ["begin", "else", "then", "loop"]
            .iter()
            .any(|kw| tokens[index - 1].word(kw));
    if !prefix_ok {
        return false;
    }
    let mut cursor = index + 2;
    while matches!(tokens.get(cursor).map(Lexeme::token), Some(Token::Comma)) {
        cursor += 2;
    }
    tokens
        .get(cursor)
        .is_some_and(|token| token.depth == 0 && token.word("in"))
}
