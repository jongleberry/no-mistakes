mod first;
mod uncertain;
mod disjoint;
mod oversized;
mod unicode_spelling;
#[path = "unicode_module.rs"]
mod café;

mod outer {
    #[cfg_attr(test, allow(dead_code), cfg_attr(unix, warn(unused_imports)))]
    mod selected;
    #[cfg_attr(test, allow(dead_code), path = "alternate.rs")]
    mod redirected;

    #[test]
    fn unrelated() {}
}

mod other {
    mod myunicode_spelling {
        #[test]
        fn unrelated() {}
    }
    mod myfirst {
        #[test]
        fn case() {}
    }
    mod myuncertain {
        #[test]
        fn case() {}
    }
    mod oversized {
        #[test]
        fn case() {}
    }
    mod outer {
        mod selected {
            #[test]
            fn duplicate() {}
        }
        mod redirected {
            #[test]
            fn duplicate() {}
        }
    }
}
