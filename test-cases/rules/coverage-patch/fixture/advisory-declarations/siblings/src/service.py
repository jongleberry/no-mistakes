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

from functools import cached_property

class Config:
    if cached:
        @cached_property
        def value(self):
            return self.load()
    elif alternate:
        @property
        def value(self):
            print("alternate")
            return self.load()
    else:
        @property
        def value(self):
            print("alternate")
            return self.load()

def factory():
    if enabled:
        def run():
            print("run")
    else:
        def run():
            print("run")
    return run

class Choice:
    match mode:
        case "a" if enabled:
            @property
            def value(self):
                print("choice")
        case "a":
            @property
            def value(self):
                print("choice")
