class Cart(object):
    def total(self):
        return 1


class Child(Cart):
    pass


def use():
    return Child().total()
