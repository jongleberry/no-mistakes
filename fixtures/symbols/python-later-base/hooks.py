from abc import ABC

class Hook:
    def __getattribute__(self, name):
        return super().__getattribute__(name)

class Item:
    def cost(self):
        return 2

class Wrapper(Item, Hook, ABC):
    pass

def read(item: Item):
    return item.cost()

class Direct(Hook):
    def cost(self):
        return 3

def direct(item: Direct):
    return item.cost()
