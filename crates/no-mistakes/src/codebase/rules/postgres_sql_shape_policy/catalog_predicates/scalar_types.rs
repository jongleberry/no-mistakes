pub(super) fn non_row_type(name: &str) -> bool {
    name.ends_with("[]")
        || matches!(
            name,
            "bigint"
                | "boolean"
                | "bytea"
                | "date"
                | "double precision"
                | "integer"
                | "interval"
                | "inet"
                | "cidr"
                | "json"
                | "jsonb"
                | "numeric"
                | "real"
                | "smallint"
                | "text"
                | "time with time zone"
                | "time without time zone"
                | "timestamp with time zone"
                | "timestamp without time zone"
                | "uuid"
        )
        || parameterized_scalar_type(name)
}

fn parameterized_scalar_type(name: &str) -> bool {
    let dialect = sqlparser::dialect::PostgreSqlDialect {};
    let Ok(mut parser) = sqlparser::parser::Parser::new(&dialect).try_with_sql(name) else {
        return false;
    };
    matches!(
        parser.parse_data_type(),
        Ok(sqlparser::ast::DataType::CharacterVarying(_)
            | sqlparser::ast::DataType::Varchar(_)
            | sqlparser::ast::DataType::Numeric(_)
            | sqlparser::ast::DataType::Time(_, _)
            | sqlparser::ast::DataType::Timestamp(_, _)
            | sqlparser::ast::DataType::Interval { .. })
    ) && parser.peek_token().token == sqlparser::tokenizer::Token::EOF
}
