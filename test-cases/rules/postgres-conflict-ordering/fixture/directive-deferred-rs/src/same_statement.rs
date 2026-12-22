async fn built_together_leading_waives_first_only() {
    /* deadlock-safe: waives first query only */
    let _ = (
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    );
}

async fn built_together_sibling_bind_waives_first_only() {
    let _ = (
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").bind(/* deadlock-safe: first sibling only */ ids),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").bind(ids),
    );
}

async fn awaited_together_leading_waives_first_only() {
    let first = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let second = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: waives first await only */
    let _ = (
        first.fetch_all(db).await,
        second.fetch_all(db).await,
    );
}

async fn awaited_together_trailing_waives_second_only() {
    let first = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let second = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let _ = (
        first.fetch_all(db).await,
        second.fetch_all(db).await,
    ); /* deadlock-safe: waives last await only */
}

async fn awaited_together_after_comma_waives_second_only() {
    let first = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let second = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let _ = (first.fetch_all(db).await, /* deadlock-safe: second sibling only */ second.fetch_all(db).await);
}

async fn awaited_together_inside_first_waives_first_only() {
    let first = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let second = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let _ = (
        first.fetch_all(/* deadlock-safe: first await only */ db).await,
        second.fetch_all(db).await,
    );
}

async fn mixed_deferred_and_inline_leading_waives_first_only() {
    let deferred = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: waives first site only */
    let _ = (
        deferred.fetch_all(db).await,
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await,
    );
}

async fn nested_deferred_inside_outer_leading_waives_outer_only() {
    let inner = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: waives outer query_with only */
    ::sqlx::query_with(
        "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(inner.fetch_one(db).await),
    );
}

async fn destructured_tuple_await_waivers_reported() {
    let (left, right) = (
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    );
    /* deadlock-safe: tuple destructuring is not tracked */
    left.fetch_all(db).await;
    /* deadlock-safe: tuple destructuring is not tracked */
    right.fetch_all(db).await;
}
