use std::path::PathBuf;

mod auto_helper;
include!("auto/part.rs");

fn bench_add() {
    let i = auto_helper::value() + part();
    let _ = PathBuf::from(format!("data/{i}.txt"));
}

criterion_group!(benches, bench_add);
criterion_main!(benches);
