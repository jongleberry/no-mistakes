#[cfg(not(test))]
use crate::tools::plant;
#[cfg(test)]
use crate::alternatives::plant;

#[test]
fn check() {
    plant::swap();
}
