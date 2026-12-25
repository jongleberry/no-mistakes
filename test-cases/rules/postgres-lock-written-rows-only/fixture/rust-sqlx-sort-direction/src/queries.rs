use sqlx::PgPool;

async fn sort_direction_for_update(db: &PgPool, direction: &str) -> Result<(), sqlx::Error> {
    // `direction` renders into the ORDER BY position, so the rendered text
    // does not parse: every lock rule must treat this execution the same
    // whether or not the identifier rule is configured.
    let fixture_sql = format!("SELECT id FROM items ORDER BY id {direction} FOR UPDATE");
    sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}
