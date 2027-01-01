from cart import Cart


class GenericCart(Cart[int]):
    pass


def generic():
    print(GenericCart().total())


def make_base():
    return Cart


class ComputedCart(make_base()):
    pass


def computed():
    print(ComputedCart().total())


class Mixin:
    def use(self):
        return self.total()


class MixedCart(Mixin, Cart):
    pass


class Conditional:
    if True:
        def total(self):
            return 1

    def use(self):
        return self.total()

class CartLeft(Cart):
    pass


class CartRight(Cart):
    def total(self):
        return 2


class CartDiamond(CartLeft, CartRight):
    pass


def diamond():
    print(CartDiamond().total())


class Assigned:
    def total(self):
        return 1

    total = None

    def use(self):
        return self.total()
