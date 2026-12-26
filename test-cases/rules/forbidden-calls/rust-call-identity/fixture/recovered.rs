pub fn broken() {
    let pending = ;
}

pub fn healthy() {
    let pending = 1;
}

mod nested {
    const BROKEN: usize = ;
    pub fn entry() {
        super::healthy();
    }
}
