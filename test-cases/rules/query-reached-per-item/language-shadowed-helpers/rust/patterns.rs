fn fetch(row: Row) { example::store::read_row(row); }
fn run(rows: Rows) {
    for row in rows {
        if let Some(fetch) = row.callback {
            fetch(row);
        } else {
            fetch(row);
        }
        match row.callback {
            Some(fetch) => fetch(row),
            None => fetch(row),
        }
        while let Some(fetch) = row.next {
            fetch(row);
        }
        fetch(row);
    }
}
