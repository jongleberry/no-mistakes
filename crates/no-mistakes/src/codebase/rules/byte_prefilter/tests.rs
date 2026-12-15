use super::*;

#[test]
fn hex_run_requires_consecutive_digits() {
    assert!(contains_hex_run(&[b'a'; 40], 40));
    assert!(!contains_hex_run(&[b'a'; 39], 40));
    let mut split = vec![b'a'; 39];
    split.push(b'_');
    split.extend([b'a'; 39]);
    assert!(!contains_hex_run(&split, 40));
    assert!(contains_hex_run(
        b"xx0123456789ABCDEFabcdef0123456789ABCDEF0123yy",
        40
    ));
}

#[test]
fn contains_bytes_matches_exact_substrings() {
    assert!(contains_bytes(b"server.listen(0)", b"listen"));
    assert!(!contains_bytes(b"server.bind((h, 0))", b"listen"));
}
