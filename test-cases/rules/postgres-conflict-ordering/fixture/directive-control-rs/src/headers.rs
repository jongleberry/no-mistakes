async fn if_cases() {
    if ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        /* deadlock-safe: body work */
        log();
    }

    if ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    } /* deadlock-safe: after closing brace */

    if /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    if ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    }
}

async fn if_let_cases() {
    if let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        /* deadlock-safe: body work */
        log(rows);
    }

    if let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    } /* deadlock-safe: after closing brace */

    if let Ok(rows) = /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    }

    /* deadlock-safe: caller sorts keys */
    if let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    }
}

async fn for_cases() {
    for row in ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.unwrap() {
        /* deadlock-safe: body work */
        log(row);
    }

    for row in ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.unwrap() {
        log(row);
    } /* deadlock-safe: after closing brace */

    for row in /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.unwrap() {
        log(row);
    }

    /* deadlock-safe: caller sorts keys */
    for row in ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.unwrap() {
        log(row);
    }
}

async fn while_cases() {
    while ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        /* deadlock-safe: body work */
        log();
    }

    while ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    } /* deadlock-safe: after closing brace */

    while /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    while ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await.is_ok() {
        log();
    }
}

async fn while_let_cases() {
    while let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        /* deadlock-safe: body work */
        log(rows);
    }

    while let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    } /* deadlock-safe: after closing brace */

    while let Ok(rows) = /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    }

    /* deadlock-safe: caller sorts keys */
    while let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await {
        log(rows);
    }
}

async fn match_cases() {
    match ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_optional(db).await {
        Ok(_) => {
            /* deadlock-safe: body work */
            log();
        }
        Err(_) => {}
    }

    match ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_optional(db).await {
        Ok(_) => log(),
        Err(_) => log(),
    } /* deadlock-safe: after closing brace */

    match /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_optional(db).await {
        Ok(_) => log(),
        Err(_) => log(),
    }

    /* deadlock-safe: caller sorts keys */
    match ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_optional(db).await {
        Ok(_) => log(),
        Err(_) => log(),
    }
}

async fn let_else_cases() {
    let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await else {
        /* deadlock-safe: diverge body */
        return;
    };

    let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await else {
        return;
    }; /* deadlock-safe: after closing brace */

    let Ok(rows) = /* deadlock-safe: caller sorts keys */ ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await else {
        return;
    };

    /* deadlock-safe: caller sorts keys */
    let Ok(rows) = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db).await else {
        return;
    };
    log(rows);
}
