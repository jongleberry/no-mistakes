from base import Base, Middle


class Child(Middle):
    def price(self):
        return 2


def quote(item: Base):
    return item.price()


def defaults(item: Child = Base(), /, other: Child = Base(), *, last: Child = Base()):
    item.price()
    other.price()
    return last.price()


def pending(item):
    return item.pending()
