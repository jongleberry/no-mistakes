class Cart:
    def total(self):
        return 2


def use():
    from cart import Cart

    def inner(value: Cart):
        return value.total()

    return inner(Cart())
