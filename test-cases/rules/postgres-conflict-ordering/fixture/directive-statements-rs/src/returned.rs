async fn returned_above() {
    /* deadlock-safe: caller orders batch keys */
    return (
      ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async fn returned_same() {
    /* deadlock-safe: caller orders batch keys */ return (
      ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async fn returned_inside() {
    return (
      ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async fn returned_after() {
    return (
      ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    ); /* deadlock-safe: caller orders batch keys */
}

async fn returned_gap() {
    /* deadlock-safe: caller orders batch keys */

    return (
      ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async fn returned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    return (
      ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}
