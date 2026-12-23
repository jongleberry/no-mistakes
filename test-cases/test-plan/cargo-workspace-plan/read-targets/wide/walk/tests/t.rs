use walkdir::WalkDir as Tree;

#[test]
fn guard() {
    println!("{}", Tree::new("src").into_iter().count());
}
