#[test]
fn dup_one() {
    let x = 1;
    let y = x + 2;
    assert_eq!(y, 3);
}

#[test]
fn dup_two() {
    let x = 1;
    let y = x + 2;
    assert_eq!(y, 3);
}

#[test]
fn prefix_longer() {
    let x = 1;
    let y = x + 2;
    assert_eq!(y, 3);
    assert!(y > 0);
}

#[test_case(1)]
#[test_case(2)]
fn parameterized_skipped(v: i32) {
    assert!(v > 0);
}

fn helper_one() {
    let x = 1;
    let y = x + 2;
    assert_eq!(y, 3);
}
