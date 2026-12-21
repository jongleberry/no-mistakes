async fn run(db: Db) {
    tokio::try_join!(sqlx::query("INSERT INTO jobs VALUES (1), (2) ON CONFLICT DO NOTHING").execute(db));
    join!(vec![sqlx::query!("SELECT 2")], format_args!("{}", sqlx::query("SELECT 3")));
    tokio::select! {
        result = sqlx::query("SELECT 4").execute(db) => handle(result),
        else => stop(),
    }
}
