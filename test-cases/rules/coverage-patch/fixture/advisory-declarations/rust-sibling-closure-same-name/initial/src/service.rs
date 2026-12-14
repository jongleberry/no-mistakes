pub fn outer(flag: bool) -> Option<&'static str> {
    let make_first = || {
        fn shared(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("first")
        }
        shared(flag)
    };
    make_first()
}
