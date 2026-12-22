async fn else_and_else_if_cases(ready: bool) {
    if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    if ready {
        log();
        /* deadlock-safe: inside if body */
    } else if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
        log();
    }

    if ready {
        log();
    } else if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
        /* deadlock-safe: inside else-if body */
        log();
    }

    if ready {
        log();
    } else if let Ok(rows) = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await {
        /* deadlock-safe: inside else-if-let body */
        log(rows);
    }

    if ready {
        log();
    } else if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    /* deadlock-safe: above outer if */
    if ready {
        log();
    } else if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
        log();
    }

    if ready {
        log();
    }
    /* deadlock-safe: caller sorts keys */
    else if ready
        && ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok()
    {
        log();
    }

    if ready {
        log();
    } else if let Ok(rows) = /* deadlock-safe: caller sorts keys */ ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await {
        log(rows);
    }
}

async fn match_arm_and_callback_cases(tag: i32, ready: bool) {
    match ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_optional(db).await {
        Ok(_) => /* deadlock-safe: inside unbraced arm */ log(),
        Err(_) => log(),
    }

    match tag {
        1 if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() => {
            /* deadlock-safe: inside arm block */
            log();
        }
        _ => {}
    }

    match tag {
        1 if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() => log(), /* deadlock-safe: after unbraced arm */
        _ => (),
    }

    match tag {
        1 if /* deadlock-safe: caller sorts keys */ ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() => log(),
        _ => (),
    }

    match tag {
        /* deadlock-safe: caller sorts keys */
        1 if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() => log(),
        _ => (),
    }

    let _ = match tag {
        1 => ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await, /* deadlock-safe: caller sorts keys */
        _ => Ok(vec![]),
    };

    let deferred_bad = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    if deferred_bad.fetch_all(db).await.is_ok() {
        /* deadlock-safe: inside body does not waive deferred header await */
        log();
    }

    let deferred_good = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: caller sorts keys */
    if deferred_good.fetch_all(db).await.is_ok() {
        log();
    }

    let _ =
        if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
            /* deadlock-safe: inside let-if body */
            1
        } else {
            0
        };

    /* deadlock-safe: caller sorts keys */
    let _ =
        if ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db).await.is_ok() {
            1
        } else {
            0
        };

    ::sqlx::query_with(
        "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE",
        build_args(|| {
            if ready {
                return default_args();
            }
            fallback_args()
        }),
    ).fetch_all(db).await; /* deadlock-safe: caller sorts keys */

    if let Ok(rows) = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) ORDER BY id FOR UPDATE").fetch_all(db).await {
        log(rows);
    }
}
