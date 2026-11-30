use ::sqlx as db;
use ::sqlx::query as run;

fn function_local_constants() {
    const run: fn(&str) = |_| {};
    run("SELECT id FROM accounts OFFSET 19");
}

fn function_local_statics() {
    static run: fn(&str) = |_| {};
    run("SELECT id FROM accounts OFFSET 20");
}

fn function_local_enum() {
    enum db {}
    impl db {
        fn query(_: &str) {}
    }
    db::query("SELECT id FROM accounts OFFSET 21");
}

fn function_local_type_alias() {
    struct Local;
    impl Local {
        fn query(_: &str) {}
    }
    type db = Local;
    db::query("SELECT id FROM accounts OFFSET 22");
}

fn function_local_union() {
    union db {
        value: i32,
    }
    impl db {
        fn query(_: &str) {}
    }
    db::query("SELECT id FROM accounts OFFSET 23");
}
