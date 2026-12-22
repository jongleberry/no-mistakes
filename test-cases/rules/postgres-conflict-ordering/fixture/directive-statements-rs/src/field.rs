async fn field_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch = Batch {
        rows: ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    };
}

async fn field_same() {
    /* deadlock-safe: caller orders batch keys */ let batch = Batch {
        rows: ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    };
}

async fn field_inside() {
    let batch = Batch {
        rows: ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    };
}

async fn field_after() {
    let batch = Batch {
        rows: ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    }; /* deadlock-safe: caller orders batch keys */
}

async fn field_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch = Batch {
        rows: ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    };
}

async fn field_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch = Batch {
        rows: ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"),
    };
}
