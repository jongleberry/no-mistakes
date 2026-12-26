use super::{Keyword, Parser, ParserError, PostgresSourceDialect, Token};
use sqlparser::ast::Statement;

/// Keep the outer cursor on the original tokens for spans and recovery. Only
/// the DDL grammar sees the reduced form already used by schema analysis.
pub(super) fn parse(parser: &mut Parser<'_>) -> Option<Result<Statement, ParserError>> {
    let alter = parser.peek_keyword(Keyword::ALTER);
    if !(alter || parser.peek_keyword(Keyword::CREATE))
        || !matches!(&parser.peek_nth_token_ref(1).token, Token::Word(word)
            if matches!(word.keyword, Keyword::TABLE | Keyword::LOCAL | Keyword::GLOBAL
                | Keyword::TEMP | Keyword::TEMPORARY | Keyword::UNLOGGED | Keyword::MATERIALIZED))
    {
        return None;
    }
    let code = (parser.index()..)
        .map(|index| parser.token_at(index))
        .take_while(|token| !matches!(token.token, Token::SemiColon | Token::EOF))
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .cloned()
        .collect::<Vec<_>>();
    let mut table_like = false;
    let rewritten = if alter {
        crate::parse::normalize_inherited_alter_table(&code)?
    } else if let Some(end) = crate::parse::ddl_compat::data_suffix(&code) {
        super::create::storage(&code[..end]).unwrap_or_else(|| code[..end].to_vec())
    } else if let Some(view) = super::create::storage(&code) {
        view
    } else {
        table_like = true;
        crate::parse::ddl_compat::rewrite_table_like(&code)?
    };
    let mut ddl = Parser::new(&PostgresSourceDialect).with_tokens_with_locations(rewritten);
    ddl.next_token();
    let statement = if alter {
        ddl.parse_alter()
    } else if table_like {
        super::table_ddl::create(&mut ddl)
    } else {
        ddl.parse_create()
    };
    let statement = statement.and_then(|statement| {
        ddl.expect_token(&Token::EOF)?;
        Ok(statement)
    });
    if statement.is_ok() {
        for _ in code {
            parser.next_token();
        }
    }
    Some(statement)
}
