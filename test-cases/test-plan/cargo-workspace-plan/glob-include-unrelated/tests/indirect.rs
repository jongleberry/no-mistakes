mod unrelated {
    use subject_macros::*;

    #[test]
    fn qualified() {
        let _ = ::std::include_bytes!("unrelated.txt");
    }

    mod child {
        #[test]
        fn builtin() {
            let _ = include_str!("unrelated.txt");
        }
    }
}

#[test]
fn other() {
    {
        use subject_macros::*;
    }
    let _ = include_str!("unrelated.txt");
}

#[test]
fn standard_glob() {
    use std::collections::*;
    assert!(VecDeque::<u8>::new().is_empty());
}
