use std::path::PathBuf;

fn timeout() {
    let i = 1;
    let _ = PathBuf::from(format!("data/{i}.txt"));
}

criterion_group!(benches, timeout);
criterion_main!(benches);
