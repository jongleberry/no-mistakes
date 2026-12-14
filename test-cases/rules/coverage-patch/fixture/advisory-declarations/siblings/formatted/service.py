from builtins import property as field, property as decorate
class Store:
    @field
    def current(self):
        print("current")

class Local:
    decorate = classmethod

    @decorate
    def read(cls):
        print("local")

class Imported:
    from builtins import staticmethod as decorate

    @decorate
    def read():
        print("imported")

def make(decorate):
    @decorate
    def read():
        print("argument")
    return read

class Named:
    def decorate(method):
        return method

    @decorate
    def read(self):
        print("named")

class Pair:
    decorate, other = classmethod, staticmethod

    @decorate
    def read(cls):
        print("pair")

class Outer:
    decorate = staticmethod

    class Inner:
        @decorate
        def read(self):
            print("nested")

from builtins import staticmethod as decorate
@decorate
def read():
    print("module")


class Details:
    field: str

    @field
    def label(self):
        print("label")

if enabled:
    from compat import property
elif fallback:
    class Fallback:
        @property
        def value(self):
            print("fallback")
else:
    class Default:
        @property
        def value(self):
            print("default")

class Override:
    @property
    def state(self):
        print("read")

    @state.setter
    def state(self, value):
        print("write")

match mode:
    case 'light' if level == 'high':
        def select():
            print("option")
    case 'dark':
        def select():
            print("option")

if mode == 'quiet':
    def announce():
        print("message")
else:
    def announce():
        print("covered")

if region == "north":
    pass
elif region == "east":
    def route():
        print("east")
elif region == "west":
    def route():
        print("west")
