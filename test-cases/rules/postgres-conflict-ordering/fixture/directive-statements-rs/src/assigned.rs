async fn assigned_above() {
    /* deadlock-safe: caller orders batch keys */
    let rows =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await;
}

async fn assigned_same() {
    /* deadlock-safe: caller orders batch keys */ let rows =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await;
}

async fn assigned_inside() {
    let rows =
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await;
}

async fn assigned_after() {
    let rows =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await; /* deadlock-safe: caller orders batch keys */
}

async fn assigned_gap() {
    /* deadlock-safe: caller orders batch keys */

    let rows =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await;
}

async fn assigned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let rows =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await;
}
