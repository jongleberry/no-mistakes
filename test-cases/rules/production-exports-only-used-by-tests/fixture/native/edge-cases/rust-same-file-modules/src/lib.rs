pub mod inner {
    pub fn helper() -> u8 {
        1
    }

    pub fn imported() -> u8 {
        2
    }
}

pub mod user {
    use crate::inner::imported;

    pub fn call() -> u8 {
        crate::inner::helper() + imported()
    }
}
