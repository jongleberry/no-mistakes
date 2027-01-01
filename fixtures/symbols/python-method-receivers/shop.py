from cart import Basket, Cart
from prime import PrimeCart


def direct():
    print(Cart().total())


def assigned():
    cart = Cart()
    print(cart.total())


def annotated(cart: Cart):
    print(cart.total())


def subclass():
    cart = PrimeCart()
    print(cart.total())


def other():
    basket = Basket()
    print(basket.total())


def forward(cart: "Cart"):
    print(cart.total())


def annotated_assignment():
    cart: Cart = Cart()
    print(cart.total())


def module_direct():
    import cart

    print(cart.Cart().total())
