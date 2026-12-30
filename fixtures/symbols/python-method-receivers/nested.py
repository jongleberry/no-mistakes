class Cart:
    def total(self):
        return 1


class Outer:
    class Cart:
        def total(self):
            return 3

        def subtotal(self):
            return self.total()


def top():
    print(Cart().total())


def nested():
    print(Outer.Cart().total())
