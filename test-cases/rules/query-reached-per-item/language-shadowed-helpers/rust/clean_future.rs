async fn clean() {}
async fn run(rows: Rows) {
    for _ in rows {
        let _future = clean();
        clean().await;
    }
}
