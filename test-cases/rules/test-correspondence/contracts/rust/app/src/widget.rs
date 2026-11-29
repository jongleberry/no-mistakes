#[derive(Default)]
pub struct Widget(pub u8);

#[cfg(test)]
mod checks {
    #[cfg(test)]
    mod cases {
        #[test]
        fn use_parent_in_pattern() {
            let super::super::Widget(value) = Default::default();
            assert_eq!(value, 0);
        }
    }
}

pub mod aliased {
    #[derive(Default)]
    pub struct Subject;

    #[cfg(test)]
    mod checks {
        #[test]
        fn use_parent_through_root_alias() {
            let _: crate::api::Subject = Default::default();
        }
    }
}

mod record {
    #[derive(Default)]
    struct Subject {
        value: u8,
    }

    #[cfg(test)]
    mod checks {
        #[test]
        fn use_parent_in_named_pattern() {
            let super::Subject { value } = Default::default();
            assert_eq!(value, 0);
        }
    }
}

#[cfg(test)]
#[path = "widget/test/unit/mod.rs"]
mod unit;

pub mod qualified {
    pub const VALUE: u8 = 1;

    #[cfg(test)]
    mod checks {
        #[test]
        fn uses_parent_in_qualified_assertion() {
            std::assert_eq!(super::VALUE, 1);
        }
    }
}

pub mod qualified_match {
    pub const VALUE: u8 = 1;

    #[cfg(test)]
    mod checks {
        #[test]
        fn uses_parent_in_qualified_matches() {
            assert!(core::matches!(super::VALUE, 1));
        }
    }
}
