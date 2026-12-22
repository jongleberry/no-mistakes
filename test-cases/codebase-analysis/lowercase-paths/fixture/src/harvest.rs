pub fn collect() {
    crate::amber::pick();
    let label = "fruit";
    println!("{label}: {:?}", (crate::amber::pick(), 1));
}
