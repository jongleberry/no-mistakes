class Cart:
    def total(self):
        return 2


def use():
    from cart import Cart

    class Scoped(Cart):
        pass

    return Scoped().total()
