from typing import Generic, TypeVar

T = TypeVar("T")


class Pep695Cart[T]:
    def generic_total(self):
        return 1


class Pep695Child(Pep695Cart[int]):
    pass


class TypingCart(Generic[T]):
    def typing_generic_total(self):
        return 1


class TypingChild(TypingCart[int]):
    pass


def use_pep695():
    return Pep695Child().generic_total()


def use_typing():
    return TypingChild().typing_generic_total()


if __name__ == "__main__":
    print("pep695 generic subscript base:", use_pep695())
    print("typing generic subscript base:", use_typing())
