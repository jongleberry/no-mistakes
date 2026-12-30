from cart import Cart

cart = Cart()


def read_global():
    global cart
    return cart.total()


def outer_nonlocal():
    cart = Cart()

    def read_nonlocal():
        nonlocal cart
        return cart.total()

    return read_nonlocal()


if __name__ == "__main__":
    print("read-only global:", read_global())
    print("read-only nonlocal:", outer_nonlocal())
