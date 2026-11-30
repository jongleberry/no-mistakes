fn check_incomplete_calls() {
    ::sqlx::query_as!();
    ::sqlx::query_as!(Account);
    ::sqlx::query!();
    ::sqlx::query!("SELECT id FROM accounts OFFSET 1" missing_comma);
    ::sqlx::query!("SELECT id FROM accounts OFFSET 2", ,);
    ::sqlx::query_as!(Account, "SELECT id FROM accounts OFFSET 3");
}

fn enclosing_textual_macro() {
    macro_rules! query {
        ($sql:literal) => { () };
    }

    mod inner {
        use ::sqlx::query;

        fn call_shadowed_macro() {
            query!("SELECT id FROM accounts OFFSET 4");
        }
    }
}
