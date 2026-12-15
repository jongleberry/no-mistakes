#[test]
fn thread_join() {
    std::thread::spawn(|| ()).join().unwrap();
}
