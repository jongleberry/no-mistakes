pub mod target {
    pub(in crate::scoped) fn near() -> u8 {
        1
    }

    pub(in crate::scoped::target) fn helper() -> u8 {
        2
    }

    pub mod below {
        pub fn reads_above() -> u8 {
            use super::*;
            helper()
        }
    }
}

use crate::left::*;

pub fn reads_a_scoped_item() -> u8 {
    use target::*;
    near()
}

pub fn passes_a_scoped_item() -> u8 {
    use target::*;
    helper()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proves_scoped_targets() {
        assert_eq!(target::below::reads_above(), 2);
        assert_eq!(reads_a_scoped_item(), 1);
        assert_eq!(passes_a_scoped_item(), 1);
    }
}
