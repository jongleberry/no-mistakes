import cart


class Cart:
    def total(self):
        return 9

    def use(self):
        return self.total()


def external():
    print(cart.Cart().total())
