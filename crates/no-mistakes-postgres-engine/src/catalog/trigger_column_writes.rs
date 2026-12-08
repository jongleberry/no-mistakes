use super::{
    trigger_functions::TriggerFunctions, CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

impl SchemaCatalog {
    /// Returns the name of a `BEFORE UPDATE FOR EACH ROW` trigger on `table` that
    /// assigns `column`, either in a resolved PL/pgSQL body (`NEW.<column> := ...`)
    /// or via `moddatetime(<column>)`.
    pub fn before_update_column_trigger<'a>(
        &'a self,
        table: &'a CatalogTable,
        column: &str,
    ) -> Option<&'a str> {
        let functions = TriggerFunctions::new(self);
        for trigger in &table.triggers {
            if trigger.timing != TriggerTiming::Before
                || !trigger.for_each_row
                || !trigger.events.contains(&TriggerEvent::Update)
            {
                continue;
            }
            let function = functions.resolve(table, trigger);
            if let Some(func) = function {
                if func.language.as_deref() == Some("plpgsql")
                    && func
                        .body
                        .as_deref()
                        .is_some_and(|body| plpgsql_assigns_new_column(body, column))
                {
                    return Some(trigger.name.as_str());
                }
            }
            if trigger.function.eq_ignore_ascii_case("moddatetime")
                && trigger.arguments.iter().any(|arg| arg == column)
                && match function {
                    None => true,
                    Some(func) => matches!(func.language.as_deref(), Some("c" | "internal")),
                }
            {
                return Some(trigger.name.as_str());
            }
        }
        None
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
    let dialect = PostgreSqlDialect {};
    let Ok(raw) = Tokenizer::new(&dialect, body).tokenize() else {
        return false;
    };
    let tokens: Vec<_> = raw
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut at_stmt_start = true;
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
                    return true;
                }
            }
        }
        let prev = index.checked_sub(1).and_then(|i| tokens.get(i));
        let next = tokens.get(index + 1);
        if matches!(token, Token::SemiColon) {
            at_stmt_start = true;
        } else if word_eq(Some(token), "IF") && !word_eq(prev, "END") {
            blocks.push(BlockKind::If);
            at_stmt_start = false;
        } else if word_eq(Some(token), "CASE") && !word_eq(prev, "END") {
            blocks.push(if at_stmt_start {
                BlockKind::CaseStmt
            } else {
                BlockKind::CaseExpr
            });
            at_stmt_start = false;
        } else if word_eq(Some(token), "END") {
            if word_eq(next, "IF") {
                if matches!(blocks.last(), Some(BlockKind::If)) {
                    blocks.pop();
                }
            } else if word_eq(next, "CASE") {
                if matches!(blocks.last(), Some(BlockKind::CaseStmt)) {
                    blocks.pop();
                }
            } else if !word_eq(next, "LOOP") && matches!(blocks.last(), Some(BlockKind::CaseExpr)) {
                blocks.pop();
            }
            at_stmt_start = false;
        } else if word_eq(Some(token), "BEGIN")
            || (word_eq(Some(token), "LOOP") && !word_eq(prev, "END"))
        {
            at_stmt_start = true;
        } else if word_eq(Some(token), "THEN") || word_eq(Some(token), "ELSE") {
            at_stmt_start = !matches!(blocks.last(), Some(BlockKind::CaseExpr));
        } else {
            at_stmt_start = false;
        }
    }
    false
}
