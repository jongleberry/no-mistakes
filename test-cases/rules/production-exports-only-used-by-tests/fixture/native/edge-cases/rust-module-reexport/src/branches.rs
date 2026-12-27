use crate::tools::plant;

pub fn trim() {
    use crate::private_garden::*;
    plant::trim();
}

pub fn grow() {
    #[cfg(feature = "local")]
    use crate::indoor::*;
    plant::grow();
}

pub fn pick() {
    use crate::optional::*;
    plant::pick();
}
