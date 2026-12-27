use crate::backup::plant;

pub fn run() {
    #[cfg(test)]
    use std::time::Duration as plant;
    let _ = plant::default();
}
