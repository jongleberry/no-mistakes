from abc import ABC


class Catalog(ABC):
    def price(self):
        return 1

    def quote(self):
        return self.price()


class CatalogView(Catalog):
    def preview(self):
        return self.price()


class ChargeError(Exception):
    def price(self):
        return 2

    def quote(self):
        return self.price()


class ChargeView(ChargeError):
    def preview(self):
        return self.price()


class Product(object):
    def price(self):
        return 3

    def quote(self):
        return self.price()


class ProductView(Product):
    def preview(self):
        return self.price()


class Plain:
    def price(self):
        return 4

    def quote(self):
        return self.price()


class PlainView(Plain):
    def preview(self):
        return self.price()


class Stable(ABC):
    def code(self):
        return 1

    def read(self):
        return self.code()


class Unchanged(Stable):
    pass
