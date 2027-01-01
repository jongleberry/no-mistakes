from cart import Cart


def use(items):
    cart = Cart()
    return [cart for cart in [cart.total()]]
