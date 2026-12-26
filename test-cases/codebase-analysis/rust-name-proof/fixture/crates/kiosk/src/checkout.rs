use tally::store::Store;

pub fn checkout() {
    let _ = Store::open();
}
