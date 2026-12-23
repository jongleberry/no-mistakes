use super::{npgsql_positional_parameters, Widening};
use crate::parse::lex_postgres_tokens;
use sqlparser::tokenizer::Token;

fn tokens(sql: &str) -> Vec<Token> {
    let (tokens, error) = lex_postgres_tokens(sql);
    assert!(error.is_none(), "{sql}: {error:?}");
    tokens
        .into_iter()
        .map(|token| token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect()
}

fn word(value: &str) -> Token {
    Token::make_word(value, None)
}

#[test]
fn the_tokenizer_keeps_the_marker_apart_from_the_name() {
    for sql in ["=@id", "(@id", ",@id"] {
        assert_eq!(tokens(sql)[1..], [Token::AtSign, word("id")], "{sql}");
    }
    assert_eq!(
        tokens("@id::uuid"),
        [Token::AtSign, word("id"), Token::DoubleColon, word("uuid")]
    );
    assert_eq!(tokens("@id)"), [Token::AtSign, word("id"), Token::RParen]);
    assert_eq!(tokens(":id"), [Token::Colon, word("id")]);
    assert_eq!(
        tokens(">=@id"),
        [Token::CustomBinaryOperator(">=@".to_owned()), word("id")]
    );
}

fn rewritten(sql: &str) -> String {
    npgsql_positional_parameters(sql).map_or_else(|| sql.to_owned(), |result| result.sql)
}

#[test]
fn names_become_padded_positional_parameters() {
    for (input, expected) in [
        ("id = @id", "id = $1 "),
        ("id=:id", "id=$1 "),
        ("(@a,@b,@A)", "($1,$2,$1)"),
        ("id = @id::uuid", "id = $1 ::uuid"),
        ("id = :id::uuid", "id = $1 ::uuid"),
        ("id = ANY(@ids)", "id = ANY($1  )"),
        ("LIMIT @limit OFFSET @offset", "LIMIT $1     OFFSET $2     "),
        ("a>@x AND b>=@y AND c<>@z", "a>$1 AND b>=$2 AND c<>$3"),
        ("data->>@key", "data->>$1  "),
        ("@id = id", "$1  = id"),
        ("id IN (@a, @b)", "id IN ($1, $2)"),
        ("id >= @a AND id <= @a", "id >= $1 AND id <= $1"),
        // Numbers start after the highest `$n` in the text.
        ("id = $1 AND t = @t", "id = $1 AND t = $2"),
        ("(@b, $7, :B)", "($8, $7, $8)"),
        ("id = @número", "id = $1     "),
        ("title = 'é@x' AND id = @id", "title = 'é@x' AND id = $1 "),
        ("x = ARRAY[:a, :b]", "x = ARRAY[$1, $2]"),
        ("x = a[1:@n]", "x = a[1:$1]"),
        ("x = @a\nAND y = @b", "x = $1\nAND y = $2"),
    ] {
        assert_eq!(rewritten(input), expected, "{input}");
    }
}

#[test]
fn other_uses_of_the_markers_stay() {
    for sql in [
        "t = '@id' AND u = ':id'",
        "t = E'@id'",
        "t = $$ @id $$",
        "\"@id\" = 1",
        "a = 1 -- @id",
        "a = 1 /* :id */",
        "tags @> tags AND tags<@tags",
        "v @@query OR v @? path",
        "x = @ -5",
        "x = a::text",
        "f(x := y)",
        "x = a[1:2] AND y = a[lo:hi]",
        "x = tags[:n] AND y = a[b[1]][:n]",
        "x = arr[x::int:y]",
        "geom @box",
        "json_object('k':v)",
        "x = @abs(x) AND y = @ delta AND z = @t.amount",
        "id = $1",
        // The tokenizer rejects this.
        "id = @id AND t = 'open",
    ] {
        assert_eq!(npgsql_positional_parameters(sql), None, "{sql}");
    }
}

#[test]
fn a_longer_parameter_reports_where_the_line_grew() {
    let result = npgsql_positional_parameters("(@a,@b,@c,@d,@e,@f,@g,@h,@i,\n@j, x)")
        .expect("named parameters");
    assert_eq!(result.sql, "($1,$2,$3,$4,$5,$6,$7,$8,$9,\n$10, x)");
    assert_eq!(
        result.widened,
        [Widening {
            line: 2,
            column: 1,
            added: 1
        }]
    );
}
