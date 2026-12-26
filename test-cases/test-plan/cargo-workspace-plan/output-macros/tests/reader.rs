#[test]
fn reader() {
    println!("{}", std::fs::read_to_string("fixtures/message.txt").unwrap());
}
