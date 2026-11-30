use sqlx::{self, query as run, FromRow};
use sqlx::{self as db};

fn queries() {
    sqlx::query!("SELECT id FROM accounts OFFSET 11");
    run("SELECT id FROM accounts OFFSET 12");
    db::query!("SELECT id FROM accounts OFFSET 13");
}

fn unrelated(run: fn(&str)) {
    run("SELECT id FROM accounts OFFSET 14");
}

mod nested {
    use sqlx::query_as as records;

    fn queries() {
        sqlx::query!("SELECT id FROM accounts OFFSET 15");
        records!(Account, "SELECT id FROM accounts OFFSET 16");
    }
}

mod local {
    use crate::local_db as sqlx;

    fn queries() {
        sqlx::query!("SELECT id FROM accounts OFFSET 17");
    }
}
