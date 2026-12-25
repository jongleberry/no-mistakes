//! Where a value stands in a statement.
use super::keyword;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

/// Whether a value follows the last of `before`.
pub(super) fn asks_for_value(before: &[Token]) -> bool {
    let Some((last, before)) = before.split_last() else {
        return false;
    };
    match last {
        // Not the `*` of `SELECT *`, which a clause may follow.
        Token::Mul => before.last().is_some_and(|factor| {
            let starts_a_list = [Keyword::SELECT, Keyword::DISTINCT, Keyword::ALL];
            !matches!(factor, Token::Comma | Token::Period)
                && keyword(factor).is_none_or(|word| !starts_a_list.contains(&word))
        }),
        Token::Eq | Token::Neq | Token::Lt | Token::Gt | Token::LtEq | Token::GtEq => true,
        Token::Plus | Token::Minus | Token::Div | Token::StringConcat | Token::Comma => true,
        token => keyword(token).is_some_and(|word| {
            use Keyword as K;
            matches!(
                word,
                K::WHERE
                    | K::AND
                    | K::OR
                    | K::NOT
                    | K::VALUES
                    | K::SELECT
                    | K::FROM
                    | K::JOIN
                    | K::ON
                    | K::BY
                    | K::LIMIT
                    | K::OFFSET
                    | K::IN
                    | K::LIKE
                    | K::ILIKE
                    | K::IS
                    | K::USING
                    | K::WHEN
                    | K::THEN
                    | K::ELSE
                    | K::CASE
                    | K::HAVING
                    | K::BETWEEN
                    | K::INTERVAL
            )
        }),
    }
}
