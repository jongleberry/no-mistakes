mod util;

criterion_group!(benches, util::bench);
criterion_main!(benches);
