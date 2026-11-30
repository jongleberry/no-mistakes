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

pub mod trait_bound {
    pub trait Marker {}
    impl Marker for u8 {}

    #[cfg(test)]
    mod checks {
        #[test]
        fn accepts_a_type_with_the_parent_trait() {
            fn requires_marker<T: super::Marker>() {}
            requires_marker::<u8>();
        }
    }
}

pub mod qualified_trait {
    pub trait Marker {
        const VALUE: u8;
    }
    impl Marker for u8 {
        const VALUE: u8 = 1;
    }

    #[cfg(test)]
    mod checks {
        #[test]
        fn uses_the_parent_trait() {
            assert_eq!(<u8 as super::Marker>::VALUE, 1);
        }
    }
}

pub mod nested {
    pub const VALUE: u8 = 1;

    #[cfg(test)]
    mod tests;
}

mod constrained {
    pub trait Marker {}

    #[cfg(all(test, any(unix, windows)))]
    mod checks {
        struct Local;
        impl super::Marker for Local {}
    }
}

mod nested_macro {
    const VALUE: u8 = 1;

    #[cfg(test)]
    mod checks {
        #[test]
        fn uses_its_parent_in_macro_arguments() {
            assert_eq!(vec![super::VALUE], vec![1]);
        }
    }
}

mod repeated_macro {
    const VALUE: u8 = 1;

    #[cfg(test)]
    mod checks {
        #[test]
        fn uses_its_parent_in_repeat_arguments() {
            assert_eq!(vec![super::VALUE; 2], vec![1; 2]);
        }
    }
}
