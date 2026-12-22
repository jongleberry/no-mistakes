async fn callback_above() {
    /* deadlock-safe: caller orders batch keys */
    schedule(|| {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async fn callback_same() {
    /* deadlock-safe: caller orders batch keys */ schedule(|| {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async fn callback_inside() {
    schedule(|| {
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async fn callback_after() {
    schedule(|| {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    }); /* deadlock-safe: caller orders batch keys */
}

async fn callback_gap() {
    /* deadlock-safe: caller orders batch keys */

    schedule(|| {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async fn callback_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    schedule(|| {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}
