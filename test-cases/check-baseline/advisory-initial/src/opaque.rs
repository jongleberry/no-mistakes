use sqlx::query;

fn lookup(sql: &str) {
    query(sql);
    query(render((sql,)));
}
