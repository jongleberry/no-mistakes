from hooks import Guarded, Product


def read(item: Guarded):
    item.guarded()
    Guarded().guarded()
    Product().value()
