use ::sqlx as Db;

fn shadowed<Db: Query>() {
    Db::query("SELECT id FROM accounts OFFSET 1");
}

fn imported() {
    Db::query("SELECT id FROM accounts OFFSET 2");
}

impl<Db: Query> Holder<Db> {
    fn shadowed() {
        Db::query("SELECT id FROM accounts OFFSET 3");
    }
}

trait Loader<Db: Query> {
    fn shadowed() {
        Db::query("SELECT id FROM accounts OFFSET 4");
    }
}
