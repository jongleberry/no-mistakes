use super::{name, Keyword, Parser, PostgresSqlStatementKind};
use crate::source::PostgresSqlDrop;
use sqlparser::parser::ParserError;

// sqlparser's DropDomain stores a single name. Read the whole list from
// the source parser so no target disappears from a multi-domain DROP.
pub(super) fn collect(parser: &mut Parser<'_>) -> Result<PostgresSqlStatementKind, ParserError> {
    parser.expect_keyword_is(Keyword::DOMAIN)?;
    let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    let names = parser.parse_comma_separated(|p| p.parse_object_name(false).map(|n| name(&n)))?;
    let cascade = parser.parse_keyword(Keyword::CASCADE);
    Ok(PostgresSqlStatementKind::Drop {
        drop: PostgresSqlDrop {
            object_type: "DOMAIN".into(),
            names,
            table: None,
            signatures: vec![],
            if_exists,
            cascade,
            restrict: !cascade && parser.parse_keyword(Keyword::RESTRICT),
            temporary: false,
        },
    })
}
