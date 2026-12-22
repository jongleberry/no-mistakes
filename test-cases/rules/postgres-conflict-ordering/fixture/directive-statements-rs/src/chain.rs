async fn chain_above() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_same() {
    /* deadlock-safe: caller orders batch keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_inside() {
    ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_after() {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await; /* deadlock-safe: caller orders batch keys */
}

async fn chain_gap() {
    /* deadlock-safe: caller orders batch keys */

    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
        .bind(keys)
        .execute(db)
        .await;
}
