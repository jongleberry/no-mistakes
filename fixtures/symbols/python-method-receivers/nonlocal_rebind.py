from cart import Basket, Cart


def nonlocal_rebind():
    cart = Cart()

    def mutate():
        nonlocal cart
        cart = Basket()

    def use():
        print(cart.total())

    return mutate, use
