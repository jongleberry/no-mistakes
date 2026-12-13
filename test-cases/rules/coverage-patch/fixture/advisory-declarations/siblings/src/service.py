class Reader:
    @property
    def value(self):
        print("value")
        print("clear")

    @value.setter
    def value(self, item):
        print("value")

    @value.deleter
    def value(self):
        print("clear")

from builtins import property as field

class Store:
    @field
    def current(self):
        print("current")

    @current.setter
    def current(self, value):
        print("current")
