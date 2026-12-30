class Hook:
    def __getattribute__(self, name):
        return super().__getattribute__(name)

class InheritedHook(Hook):
    pass

class Item:
    def cost(self):
        return 2

class Wrapper(Item, InheritedHook):
    pass

class Direct(InheritedHook):
    def cost(self):
        return 3

def direct(item: Direct):
    return item.cost()
