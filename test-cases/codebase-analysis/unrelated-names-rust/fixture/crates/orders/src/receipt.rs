use crate::cart::Cart;
use crate::Store;

pub fn receipt(cart: Cart, _store: Store) -> u32 {
    cart.total_cents()
}
