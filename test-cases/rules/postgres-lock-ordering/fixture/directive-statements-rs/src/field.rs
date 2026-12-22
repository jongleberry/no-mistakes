async fn field_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch = Batch {
        rows: ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    };
}

async fn field_same() {
    /* deadlock-safe: caller orders batch keys */ let batch = Batch {
        rows: ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    };
}

async fn field_inside() {
    let batch = Batch {
        rows: ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    };
}

async fn field_after() {
    let batch = Batch {
        rows: ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    }; /* deadlock-safe: caller orders batch keys */
}

async fn field_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch = Batch {
        rows: ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    };
}

async fn field_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch = Batch {
        rows: ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    };
}
