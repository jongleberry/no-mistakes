class Replacement:
    def new_total(self):
        return 2


class NewCart:
    def __new__(cls):
        return Replacement()

    def new_total(self):
        return 1


def use():
    return NewCart().new_total()


class InheritedNew(NewCart):
    pass


def use_inherited():
    return InheritedNew().new_total()


if __name__ == "__main__":
    print("new override:", use())
    print("inherited new override:", use_inherited())
