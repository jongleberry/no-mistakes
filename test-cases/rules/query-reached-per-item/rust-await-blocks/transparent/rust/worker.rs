async fn run() {
    for row in 0..3 {
        async {}.await;
        ({ async {} }).await;
        ({ { (async {}) } }).await;
        ({ async { example::store::read_row(row) } }).await;
        ({ { load(row) } }).await;
    }
}

async fn load(row: u32) {
    example::store::read_row(row);
}
