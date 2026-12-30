from cart import Cart


def alias_replacement():
    cart = Cart()
    alias = cart
    alias.total = lambda: 2
    return cart.total()


if __name__ == "__main__":
    print("alias member replacement:", alias_replacement())
