use example_app::sibling::VALUE;

#[test]
fn wrong_local_module() { assert_eq!(VALUE, 1); }
