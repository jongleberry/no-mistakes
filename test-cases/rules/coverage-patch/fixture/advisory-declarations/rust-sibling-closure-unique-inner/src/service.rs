pub fn outer(flag: bool) -> (Option<&'static str>, Option<&'static str>) {
    let make_first = || {
        fn shared(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            fn validate(flag: bool) -> Option<&'static str> {
                if flag {
                    return None;
                }
                Some("valid")
            }
            validate(flag)
        }
        shared(flag)
    };
    let make_second = || {
        fn shared(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("second")
        }
        shared(flag)
    };
    (make_first(), make_second())
}
