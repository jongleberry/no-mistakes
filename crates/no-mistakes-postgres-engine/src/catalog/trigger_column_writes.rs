use super::{
    trigger_functions::TriggerFunctions, CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

impl SchemaCatalog {
    /// Returns the name of a `BEFORE UPDATE FOR EACH ROW` trigger on `table` that
    /// assigns `column`, either in a resolved PL/pgSQL body (`NEW.<column> := ...`)
    /// or via a trigger argument (`moddatetime(<column>)`).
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
            if trigger
                .arguments
                .iter()
                .any(|arg| arg_matches_column(arg, column))
                && match function {
                    None => true,
                    Some(func) => {
                        matches!(func.language.as_deref(), Some("c" | "internal"))
                            || func.body.as_deref().is_some_and(references_tg_argv)
                    }
                }
            {
                return Some(trigger.name.as_str());
            }
        }
        None
    }
}

fn arg_matches_column(arg: &str, column: &str) -> bool {
    let trimmed = arg.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.replace("\"\"", "\"") == column
    } else {
        trimmed.eq_ignore_ascii_case(column)
    }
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
    for index in 0..tokens.len() {
        let at_stmt_start = index == 0 || is_statement_boundary(&tokens[index - 1]);
        if !at_stmt_start {
            continue;
        }
        let Some(Token::Word(new_word)) = tokens.get(index) else {
            continue;
        };
        if new_word.quote_style.is_some() || !new_word.value.eq_ignore_ascii_case("NEW") {
            continue;
        }
        if tokens.get(index + 1) != Some(&Token::Period) {
            continue;
        }
        let Some(Token::Word(col_word)) = tokens.get(index + 2) else {
            continue;
        };
        let col_matches = if col_word.quote_style.is_some() {
            col_word.value == column
        } else {
            col_word.value.to_ascii_lowercase() == column
        };
        if !col_matches {
            continue;
        }
        let assigns = matches!(tokens.get(index + 3), Some(Token::Assignment | Token::Eq));
        if assigns {
            return true;
        }
    }
    false
}

fn is_statement_boundary(token: &Token) -> bool {
    match token {
        Token::SemiColon => true,
        Token::Word(word) if word.quote_style.is_none() => {
            word.value.eq_ignore_ascii_case("BEGIN")
                || word.value.eq_ignore_ascii_case("THEN")
                || word.value.eq_ignore_ascii_case("ELSE")
                || word.value.eq_ignore_ascii_case("LOOP")
        }
        _ => false,
    }
}

fn references_tg_argv(body: &str) -> bool {
    let dialect = PostgreSqlDialect {};
    let Ok(tokens) = Tokenizer::new(&dialect, body).tokenize() else {
        return false;
    };
    tokens.into_iter().any(|token| {
        matches!(token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("TG_ARGV"))
    })
}
