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
