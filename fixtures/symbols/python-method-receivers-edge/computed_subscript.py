class Cart:
    def subscript_total(self):
        return 1

    def __class_getitem__(cls, item):
        return Basket


class Basket:
    def subscript_total(self):
        return 2


class Child(Cart[int]):
    pass


class CustomBase:
    def __class_getitem__(cls, item):
        return Basket


class InheritedCustom(CustomBase):
    pass


class InheritedChild(InheritedCustom[int]):
    pass


def use():
    return Child().subscript_total()


def use_inherited():
    return InheritedChild().subscript_total()


if __name__ == "__main__":
    print("computed subscript base:", use())
    print("inherited computed subscript base:", use_inherited())
