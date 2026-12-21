use crate::calc::prod_used;
use crate::reexported_prod;

pub fn run_all() -> i32 {
    prod_used() + reexported_prod()
}

#[cfg(test)]
mod tests {
    use crate::calc::crate_test_only;

    #[test]
    fn exercises_crate_helper() {
        let _ = crate_test_only();
    }
}
