async fn fetch(id: u64) {
    let query = async { example::store::read_row(id); };
    query.await;
}
async fn run(ids: Vec<u64>) {
    for id in ids {
        let pending = fetch(id);
        pending.await;
        fetch(id).await;
    }
}
