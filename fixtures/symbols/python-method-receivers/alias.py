from cart import Cart as AliasedCart


def aliased_direct():
    print(AliasedCart().total())


def aliased_assigned():
    cart = AliasedCart()
    print(cart.total())


def aliased_annotated(cart: AliasedCart):
    print(cart.total())
