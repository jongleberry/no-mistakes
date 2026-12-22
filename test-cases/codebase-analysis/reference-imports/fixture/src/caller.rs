use crate::grove::{gather, plant, water};

pub fn tend() {
    plant();
    water();
    gather();
}
