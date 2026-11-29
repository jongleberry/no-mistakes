use ::sqlx::query as read;
use crate::local_db as sqlx;

fn queries() {
    let r#read = |_: &str| {};
    read("SELECT id FROM accounts OFFSET 8");
    sqlx::query!("SELECT id FROM accounts OFFSET 9");
    ::sqlx::query!("SELECT id FROM accounts OFFSET 10");
}
