fn decorated() {
    /* deadlock-safe: caller orders batch keys */
    #[allow(unused_variables)]
    let rows = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

fn submit() {
    schedule(|| {
        /* deadlock-safe: caller orders batch keys */
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async fn separate_reasons() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query_with("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING", arguments_for(::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_one(db).await));
}
