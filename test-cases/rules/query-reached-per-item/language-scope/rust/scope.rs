fn fetch(row: Row) { example::store::read_row(row); }
struct Worker;
impl Worker { fn fetch(row: Row) {} }
async fn load(row: Row) { example::store::read_row(row); }

async fn run(rows: Rows, callbacks: Callbacks) {
    callbacks.iter().for_each(|(fetch, row)| fetch(row));
    for (fetch, row) in callbacks {
        fetch(row);
    }
    for row in rows {
        fetch(row);
        {
            use other::lookup as fetch;
            fetch(row);
        }
        let _future = load(row);
        (load(row)).await;
        fetch(row);
    }
}

fn separate(rows: Rows) {
    for row in rows {
        fetch(row);
    }
}

fn imported(rows: Rows) {
    use other::lookup as fetch;
    for row in rows {
        fetch(row);
    }
}
