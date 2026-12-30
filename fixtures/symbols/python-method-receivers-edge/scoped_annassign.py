class Cart:
    def total(self):
        return 2


def use():
    from cart import Cart

    value: Cart = Cart()
    return value.total()
