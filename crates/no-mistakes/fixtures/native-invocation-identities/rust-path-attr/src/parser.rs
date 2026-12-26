fn helper() -> u8 {
    1
}

pub fn parse() -> u8 {
    helper()
}

pub mod plain_child;

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;

pub mod inner {
    pub(super) fn inner_helper() -> u8 {
        2
    }

    #[cfg(test)]
    #[path = "inline_tests.rs"]
    mod checks;
}
