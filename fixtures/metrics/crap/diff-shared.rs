fn outer(choice: bool) {
    if choice {
        fn check(flag: bool) { if flag {} }
    } else {
        fn check(flag: bool) { if flag {} }
    }
}
