use std::future::Future;

async fn load(row: u32) {
    example::store::read_row(row);
}

async fn run() {
    for row in 0..3 {
        ({ example::store::read_row(row); async {} }).await;
        ({ { let load = || async {}; load() } }).await;
        let future = load(row);
        ({ future }).await;
        ('future: {
            load(if row == 0 { break 'future load(row) } else { row })
        }).await;
        ({ make_future(row) }).await;
    }
}

fn make_future(row: u32) -> impl Future<Output = ()> {
    async move { example::store::read_row(row); }
}
