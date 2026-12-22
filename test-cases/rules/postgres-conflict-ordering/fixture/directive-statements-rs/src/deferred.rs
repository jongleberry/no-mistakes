async fn deferred_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn deferred_same() {
    /* deadlock-safe: caller orders batch keys */ let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn deferred_inside() {
    let batch =
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn deferred_after() {
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
    batch.fetch_all(db).await;
}

async fn deferred_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn deferred_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}
