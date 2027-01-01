from abc import ABC
from missing_package import Model


class Base(ABC):
    def price(self):
        return 1

    def total(self):
        return self.price()


class OrderError(Exception):
    def code(self):
        return 2

    def describe(self):
        return self.code()


class Order(Model):
    def amount(self):
        return 3

    def subtotal(self):
        return self.amount()
