use super::{
    trigger_functions::TriggerFunctions, CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

/// What the `BEFORE UPDATE FOR EACH ROW` triggers on a table do to one column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerColumnWrite<'a> {
    /// No such trigger writes the column; every one was analyzed.
    None,
    /// The named trigger assigns the column.
    Maintained(&'a str),
    /// The named trigger could not be analyzed (function missing from the
    /// catalog, not PL/pgSQL, or an untokenizable body) and no other trigger
    /// was proven to write the column.
    Unanalyzable(&'a str),
}

impl SchemaCatalog {
    /// Returns the name of a `BEFORE UPDATE FOR EACH ROW` trigger on `table` that
    /// assigns `column`, either in a resolved PL/pgSQL body (`NEW.<column> := ...`)
    /// or via `moddatetime(<column>)`.
    pub fn before_update_column_trigger<'a>(
        &'a self,
        table: &'a CatalogTable,
        column: &str,
    ) -> Option<&'a str> {
        match self.before_update_column_write(table, column) {
            TriggerColumnWrite::Maintained(name) => Some(name),
            _ => None,
        }
    }

    /// Like `before_update_column_trigger`, but separates a trigger proven not
    /// to write `column` from one that cannot be analyzed.
    pub fn before_update_column_write<'a>(
        &'a self,
        table: &'a CatalogTable,
        column: &str,
    ) -> TriggerColumnWrite<'a> {
        let functions = TriggerFunctions::new(self);
        let mut unanalyzable = None;
        for trigger in &table.triggers {
            if trigger.timing != TriggerTiming::Before
                || !trigger.for_each_row
                || !trigger.events.contains(&TriggerEvent::Update)
            {
                continue;
            }
            let name = trigger.name.as_str();
            let function = functions.resolve(table, trigger);
            let is_moddatetime = trigger.function.eq_ignore_ascii_case("moddatetime")
                && match function {
                    None => true,
                    Some(func) => matches!(func.language.as_deref(), Some("c" | "internal")),
                };
            if is_moddatetime {
                if trigger.arguments.iter().any(|arg| arg == column) {
                    return TriggerColumnWrite::Maintained(name);
                }
                continue;
            }
            let verdict = function
                .filter(|func| func.language.as_deref() == Some("plpgsql"))
                .and_then(|func| func.body.as_deref())
                .and_then(|body| plpgsql_writes_new_column(body, column));
            match verdict {
                Some(true) => return TriggerColumnWrite::Maintained(name),
                Some(false) => {}
                None => {
                    unanalyzable.get_or_insert(name);
                }
            }
        }
        unanalyzable.map_or(TriggerColumnWrite::None, TriggerColumnWrite::Unanalyzable)
    }
}

#[derive(Clone, Copy)]
enum BlockKind {
    If,
    CaseStmt,
    CaseExpr,
}

fn word_eq(token: Option<&Token>, kw: &str) -> bool {
    matches!(
        token,
        Some(Token::Word(word)) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(kw)
    )
}

pub(super) fn plpgsql_assigns_new_column(body: &str, column: &str) -> bool {
    plpgsql_writes_new_column(body, column) == Some(true)
}

/// `None` when the body cannot be tokenized.
fn plpgsql_writes_new_column(body: &str, column: &str) -> Option<bool> {
    let dialect = PostgreSqlDialect {};
    let raw = Tokenizer::new(&dialect, body).tokenize().ok()?;
    let tokens: Vec<_> = raw
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut at_stmt_start = true;
    let mut after_end_closer = false;
    let mut blocks: Vec<BlockKind> = Vec::new();
    for index in 0..tokens.len() {
        let token = &tokens[index];
        if at_stmt_start
            && word_eq(Some(token), "NEW")
            && tokens.get(index + 1) == Some(&Token::Period)
        {
            if let Some(Token::Word(col_word)) = tokens.get(index + 2) {
                let col_matches = if col_word.quote_style.is_some() {
                    col_word.value == column
                } else {
                    col_word.value.to_ascii_lowercase() == column
                };
                if col_matches
                    && matches!(tokens.get(index + 3), Some(Token::Assignment | Token::Eq))
                {
                    return Some(true);
                }
            }
        }
        let next = tokens.get(index + 1);
        if matches!(token, Token::SemiColon) {
            at_stmt_start = true;
            after_end_closer = false;
        } else if word_eq(Some(token), "IF") && !after_end_closer {
            blocks.push(BlockKind::If);
            at_stmt_start = false;
            after_end_closer = false;
        } else if word_eq(Some(token), "CASE") && !after_end_closer {
            blocks.push(if at_stmt_start {
                BlockKind::CaseStmt
            } else {
                BlockKind::CaseExpr
            });
            at_stmt_start = false;
            after_end_closer = false;
        } else if word_eq(Some(token), "END") {
            if matches!(blocks.last(), Some(BlockKind::CaseExpr)) {
                blocks.pop();
                after_end_closer = false;
            } else {
                if (word_eq(next, "IF") && matches!(blocks.last(), Some(BlockKind::If)))
                    || (word_eq(next, "CASE") && matches!(blocks.last(), Some(BlockKind::CaseStmt)))
                {
                    blocks.pop();
                }
                after_end_closer = true;
            }
            at_stmt_start = false;
        } else if word_eq(Some(token), "BEGIN")
            || (word_eq(Some(token), "LOOP") && !after_end_closer)
        {
            at_stmt_start = true;
            after_end_closer = false;
        } else if word_eq(Some(token), "THEN") || word_eq(Some(token), "ELSE") {
            at_stmt_start = !matches!(blocks.last(), Some(BlockKind::CaseExpr));
            after_end_closer = false;
        } else {
            at_stmt_start = false;
            after_end_closer = false;
        }
    }
    Some(false)
}
