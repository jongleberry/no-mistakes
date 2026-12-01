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

mod external_module;

fn unresolved_operands(tail: &str) {
    ::sqlx::query!(tail + " OFFSET 5");
    ::sqlx::query!(("SELECT id FROM accounts OFFSET 6") + tail);
    ::sqlx::query!((tail));
    ::sqlx!();
}

mod extern_and_trait_shadow {
    extern crate other as sqlx;
    use ::sqlx::query as real_query;
    trait query = Clone;

    fn queries() {
        sqlx::query("SELECT id FROM accounts OFFSET 7");
        ::other::query("SELECT id FROM accounts OFFSET 8");
        real_query("SELECT id FROM accounts OFFSET 9");
    }
}
