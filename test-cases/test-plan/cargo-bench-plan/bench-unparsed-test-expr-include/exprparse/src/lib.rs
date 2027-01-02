#[cfg(test)]
mod external_tests;

#[cfg(test)]
mod inline_tests {
    fn inline_value() -> i32 {
        include!("inline_fragment.rs")
    }
}

pub fn value() -> u8 {
    1
}
