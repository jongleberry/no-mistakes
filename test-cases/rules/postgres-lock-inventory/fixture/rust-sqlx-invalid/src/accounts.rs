async fn reserve(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE"
