async fn array_above() {
    /* deadlock-safe: caller orders batch keys */
    let tasks = [
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ];
}

async fn array_same() {
    /* deadlock-safe: caller orders batch keys */ let tasks = [
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ];
}

async fn array_inside() {
    let tasks = [
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ];
}

async fn array_after() {
    let tasks = [
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ]; /* deadlock-safe: caller orders batch keys */
}

async fn array_gap() {
    /* deadlock-safe: caller orders batch keys */

    let tasks = [
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ];
}

async fn array_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let tasks = [
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    ];
}
