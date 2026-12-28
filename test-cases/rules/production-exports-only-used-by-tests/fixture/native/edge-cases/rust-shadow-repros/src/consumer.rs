mod generic {
    use crate::tools::*;

    fn run<crop: Default>() {
        let _ = crop::default();
    }

    fn outside() {
        crop::outside();
    }
}

mod external {
    use crate::tools::crop;

    fn value() {
        use std::f64::consts::PI as crop;
        crop::value();
    }

    fn unknown() {
        use std::mem::drop as crop;
        crop::ambiguous();
    }

    fn ty() {
        use std::primitive::u32 as crop;
        let _ = crop::from_str_radix("1", 10);
    }
}

#[test]
fn check() {
    crate::tools::crop::default();
    crate::tools::crop::outside();
    crate::tools::crop::value();
    crate::tools::crop::ambiguous();
    crate::tools::crop::from_str_radix();
}
