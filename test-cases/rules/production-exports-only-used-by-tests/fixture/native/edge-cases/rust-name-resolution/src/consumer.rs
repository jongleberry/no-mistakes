#[cfg(not(test))]
use crate::tools::*;
#[cfg(test)]
use crate::alternative::*;

#[test]
fn check() {
    crop::sow();
}

mod unrelated {
    use crate::tools::*;
    #[cfg(test)]
    use crate::alternative::*;

    #[test]
    fn check() {
        other::tend();
    }
}
