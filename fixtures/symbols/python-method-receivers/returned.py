from cart import Cart


def make_cart():
    return Cart()


def use():
    cart = make_cart()
    print(cart.total())
