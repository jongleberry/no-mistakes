async fn nested_above() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    );
}

async fn nested_same() {
    /* deadlock-safe: caller orders batch keys */ ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    );
}

async fn nested_inside() {
    ::sqlx::query_with(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    );
}

async fn nested_after() {
    ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    ); /* deadlock-safe: caller orders batch keys */
}

async fn nested_gap() {
    /* deadlock-safe: caller orders batch keys */

    ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    );
}

async fn nested_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        arguments_for(::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await)
    );
}
