use crate::right::*;

pub fn reads_the_inner_prelude() -> u8 {
    use crate::prelude::*;
    helper()
}

pub fn passes_the_inner_prelude() -> u8 {
    use crate::prelude::*;
    only_right()
}

pub fn calls_through_the_prelude() -> u8 {
    crate::prelude::helper()
}

pub fn calls_an_inline_reexport() -> u8 {
    crate::prelude::inline::only_right()
}

pub mod names {
    pub mod only_right {}
}

pub fn passes_a_module_of_the_same_name() -> u8 {
    use names::*;
    only_right()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proves_shadow_targets() {
        assert_eq!(reads_the_inner_prelude(), 1);
        assert_eq!(passes_the_inner_prelude(), 3);
        assert_eq!(calls_through_the_prelude(), 1);
        assert_eq!(calls_an_inline_reexport(), 3);
        assert_eq!(passes_a_module_of_the_same_name(), 3);
    }
}
