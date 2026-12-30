from view import Base, First, Readable
from hooks import Item

def total(b: Base):
    return b.price()

def inherited(b: First):
    return b.fee()

def readable(b: Readable):
    return b.amount()

def intercepted(item: Item):
    return item.cost()
