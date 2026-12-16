async fn trailing_call() {
    tokio::select! {
        _ = first() => { if ready() { go() } }.finish(),
        _ = second() => (),
    }
}

async fn trailing_try() -> Result<(), ()> {
    tokio::select! {
        _ = first() => { risky() }?,
    }
    Ok(())
}

async fn else_last() {
    tokio::select! { _ = first() => (), else => () }
}

async fn else_first() {
    tokio::select! { else => (), _ = first() => () }
}

async fn else_twice() {
    tokio::select! { _ = first() => (), else => (), else => () }
}
