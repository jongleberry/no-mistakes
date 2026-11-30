use companion::*;

fn statements() {
    sqlx::query("SELECT id FROM accounts OFFSET 7");
    ::sqlx::query!("SELECT id FROM accounts WHERE id = $1 OFFSET 8", account_id,);
    ::sqlx::query_file!("query.sql");
}
