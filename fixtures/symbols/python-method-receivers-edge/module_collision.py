class cart:
    class Cart:
        def total(self):
            return 2


def use():
    from cart import Cart

    return Cart().total()
