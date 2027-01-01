from base import Base
from child import Child


def run(slots, items):
    item: Base = Child()
    item.price()
    Base().price()
    Child().quote()
    return [0 for slots[item.price()] in items]


class Factory:
    def __new__(cls):
        return Child()

    def price(self):
        return 3


def replaced():
    item: Factory = Factory()
    return item.price()


class Meta(type):
    def __call__(cls):
        return Child()


class Proxy(metaclass=Meta):
    def price(self):
        return 4


Proxy().price()
