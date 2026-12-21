use sqlx::query as run;
fn example() {
    custom!(fetch => { run("SELECT 1") });
    custom!(fetch => sqlx::query!("SELECT 2"));
    custom!(fetch => other::query("SELECT 3"));
    custom!(fetch => "sqlx::query()");
}
