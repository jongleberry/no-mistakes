from builtins import property as field
class Store:
    @property
    def current(self):
        print("current")
