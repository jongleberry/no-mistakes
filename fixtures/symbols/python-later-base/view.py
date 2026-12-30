from abc import ABC

class Base:
    def price(self):
        return 1

    def total(self):
        return self.price()

class View(Base, ABC):
    pass
