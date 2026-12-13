pub fn outer(flag: bool) -> (Option<&'static str>, Option<&'static str>) {
    let _prefix = || 1usize;
    let make_first = || {
        fn first(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("first")
        }
        first(flag)
    };
    let make_second = || {
        fn second(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("second")
        }
        second(flag)
    };
    let _ = _prefix();
    (make_first(), make_second())
}
