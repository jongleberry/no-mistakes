fn unsupported_only() {
    ::sqlx::query("SELECT id FROM accounts OFFSET 3");
