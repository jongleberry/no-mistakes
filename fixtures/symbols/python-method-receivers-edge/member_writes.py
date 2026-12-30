from cart import Cart


def instance_replacement():
    cart = Cart()
    cart.total = lambda: 2
    return cart.total()


if __name__ == "__main__":
    print("instance member replacement:", instance_replacement())
