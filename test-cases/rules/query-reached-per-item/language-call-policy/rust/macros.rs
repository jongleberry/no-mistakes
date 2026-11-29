fn load(items: Vec<String>) {
    for item in items {
        let _ = vec![example::store::read_row(&item)];
        report!(item => example::store::read_row(&item));
    }
    report!(outside_loop);
}
