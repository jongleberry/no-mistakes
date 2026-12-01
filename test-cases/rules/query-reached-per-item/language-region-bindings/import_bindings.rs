use crate::source::{first as imported, second};

fn fetch(item: Row) {}

fn check(rows: Vec<Row>) {
    struct Local;
    for row in rows {
        imported(row);
        example::store::read_row(row);
    }
}

fn local(rows: Vec<Row>) {
    use crate::alternate::{fetch, *};
    for row in rows {
        fetch(row);
    }
}

mod nested {
    fn check(rows: Vec<Row>) {
        for row in rows {
            fetch(row);
        }
    }
}
