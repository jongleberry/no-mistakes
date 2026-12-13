from builtins import property as field
class Store:
    @field
    def current(self):
        print("current")
