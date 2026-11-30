use ::sqlx as Db;

fn shadowed<Db: Query>() {
    Db::query("SELECT id FROM accounts OFFSET 1");
}

fn imported() {
    Db::query("SELECT id FROM accounts OFFSET 2");
}
