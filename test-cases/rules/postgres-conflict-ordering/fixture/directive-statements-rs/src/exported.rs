pub async fn exported_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

pub async fn exported_same() {
    /* deadlock-safe: caller orders batch keys */ let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

pub async fn exported_inside() {
    let batch =
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

pub async fn exported_after() {
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
}

pub async fn exported_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

pub async fn exported_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch =
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}
