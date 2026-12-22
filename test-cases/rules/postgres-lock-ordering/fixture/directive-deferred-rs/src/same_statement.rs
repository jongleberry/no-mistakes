async fn built_together_leading_waives_first_only() {
    /* deadlock-safe: waives first query only */
    let _ = (
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    );
}

async fn built_together_sibling_bind_waives_first_only() {
    let _ = (
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").bind(/* deadlock-safe: first sibling only */ ids),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").bind(ids),
    );
}

async fn awaited_together_leading_waives_first_only() {
    let first = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let second = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: waives first await only */
    let _ = (
        first.fetch_all(db).await,
        second.fetch_all(db).await,
    );
}

async fn awaited_together_trailing_waives_second_only() {
    let first = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let second = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let _ = (
        first.fetch_all(db).await,
        second.fetch_all(db).await,
    ); /* deadlock-safe: waives last await only */
}

async fn awaited_together_after_comma_waives_second_only() {
    let first = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let second = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let _ = (first.fetch_all(db).await, /* deadlock-safe: second sibling only */ second.fetch_all(db).await);
}

async fn awaited_together_inside_first_waives_first_only() {
    let first = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let second = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let _ = (
        first.fetch_all(/* deadlock-safe: first await only */ db).await,
        second.fetch_all(db).await,
    );
}

async fn mixed_deferred_and_inline_leading_waives_first_only() {
    let deferred = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: waives first site only */
    let _ = (
        deferred.fetch_all(db).await,
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await,
    );
}

async fn nested_deferred_inside_outer_leading_waives_outer_only() {
    let inner = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: waives outer query_with only */
    ::sqlx::query_with(
        "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE",
        arguments_for(inner.fetch_one(db).await),
    );
}

async fn destructured_tuple_await_waivers_reported() {
    let (left, right) = (
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    );
    /* deadlock-safe: tuple destructuring is not tracked */
    left.fetch_all(db).await;
    /* deadlock-safe: tuple destructuring is not tracked */
    right.fetch_all(db).await;
}
