from external import External

class Base:
    def price(self):
        return 1

    def total(self):
        return self.price()

class View(Base, External):
    pass

class Parent:
    def fee(self):
        return 2

class First(Parent):
    pass

class InheritedView(First, External):
    pass

class Readable:
    def amount(self):
        return 3

class Mixin:
    pass

class ReadableView(Readable, Mixin):
    pass
