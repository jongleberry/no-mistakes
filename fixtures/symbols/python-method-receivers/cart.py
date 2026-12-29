class Cart:
    def total(self):
        return 1

    def subtotal(self):
        return self.total()

    def unused(self):
        return 0

    def looseonly(self):
        return 2

    def __class_getitem__(cls, _item):
        return cls


class Basket:
    def total(self):
        return 2
